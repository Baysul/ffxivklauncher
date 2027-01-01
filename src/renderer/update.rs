//! Install a complete signed release beside the player's manually staged builds.
use super::{COMPILER, D3D11, Pair, Version, lock, manual, sha256};
use crate::settings;
use anyhow::{Context as _, Result, ensure};
use flate2::read::GzDecoder;
use reqwest::blocking::Client;
use ring::signature;
use rustix::fs::{CWD, RenameFlags, renameat_with};
use semver::Version as Number;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read},
    os::unix::fs::PermissionsExt as _,
    path::Path,
    time::{Duration, Instant},
};

const LATEST: &str = "https://api.github.com/repos/Baysul/ffxivk/releases/latest";
const DOWNLOAD: &str = "https://github.com/Baysul/ffxivk/releases/download";
const KEY: &[u8] = include_bytes!("release-key.der");
const CHECK: &str = "ffxivk-sigcheck";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn stable(tag: &str) -> Result<Number> {
    let number = Number::parse(tag.strip_prefix('v').context("Missing v in release tag")?)?;
    ensure!(
        number.pre.is_empty() && number.build.is_empty(),
        "Expected a stable ffxivk release"
    );
    Ok(number)
}

fn get(client: &Client, deadline: Instant, url: &str, limit: u64) -> Result<Vec<u8>> {
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .context("ffxivk update timed out")?;
    let mut data = Vec::new();
    client
        .get(url)
        .timeout(remaining)
        .send()?
        .error_for_status()?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= limit, "ffxivk download is too large");
    Ok(data)
}

/// Remember the files extracted from the verified archive. A damaged local copy must
/// not run an incomplete sigcheck or mix the two DLLs, even while GitHub is offline.
#[derive(Deserialize, Serialize, PartialEq)]
struct Installed {
    tag: String,
    compiler: String,
    check: String,
    metadata: String,
}

impl Installed {
    fn read(dir: &Path) -> Result<Self> {
        let bytes = fs::read(dir.join("release.json"))?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn inspect(dir: &Path, pair: &Pair) -> Result<Self> {
        let version =
            Version::read(dir, pair).context("Invalid ffxivk version.json or DLL hash")?;
        Ok(Self {
            tag: version.name,
            compiler: sha256(&pair.compiler),
            check: sha256(&fs::read(dir.join(CHECK))?),
            metadata: sha256(&fs::read(dir.join("version.json"))?),
        })
    }
}

pub(super) fn installed_pair(dir: &Path) -> Result<Pair> {
    let pair = Pair::read(dir)?;
    ensure!(
        Installed::inspect(dir, &pair)? == Installed::read(dir)?,
        "Damaged ffxivk installation"
    );
    Ok(pair)
}

/// Only replace a folder we installed. Check again under the installation lock in case
/// another launcher finished its download first.
fn current(dir: &Path, latest: &Number) -> Result<bool> {
    if !dir.try_exists()? {
        return Ok(false);
    }
    let installed = stable(&Installed::read(dir)?.tag)?;
    Ok(installed > *latest || (installed == *latest && installed_pair(dir).is_ok()))
}

pub fn update() -> Result<()> {
    if manual().is_some() {
        return Ok(());
    }
    let client = Client::builder()
        .user_agent(concat!("ffxivk-launcher/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(4))
        .build()?;
    let deadline = Instant::now() + Duration::from_secs(20);
    let release: Release = serde_json::from_slice(&get(&client, deadline, LATEST, 512 * 1024)?)?;
    ensure!(
        !release.draft && !release.prerelease,
        "Unpublished or preview release"
    );
    let tag = release.tag_name;
    let latest = stable(&tag)?;
    let home = settings::data_home().join("ffxivk");
    let dir = home.join("release");
    if current(&dir, &latest)? {
        return Ok(());
    }

    // Only the version comes from the API. Verify before even opening the gzip stream.
    let url = format!("{DOWNLOAD}/{tag}/ffxivk-{tag}.tar.gz");
    let sig = get(&client, deadline, &format!("{url}.sig"), 1024)?;
    let package = get(&client, deadline, &url, 64 * 1024 * 1024)?;
    signature::UnparsedPublicKey::new(&signature::RSA_PKCS1_2048_8192_SHA256, KEY)
        .verify(&package, &sig)
        .map_err(|_| anyhow::anyhow!("Invalid ffxivk release signature"))?;

    settings::create_dir(&home)?;
    let staged = tempfile::tempdir_in(&home)?;
    unpack(&tag, &package, staged.path())?;
    let _lock = lock()?;
    if manual().is_some() || current(&dir, &latest)? {
        return Ok(());
    }
    if dir.try_exists()? {
        // The old folder leaves with staged. Readers hold the same lock while looking at the files.
        renameat_with(CWD, staged.path(), CWD, &dir, RenameFlags::EXCHANGE)?;
    } else {
        fs::rename(staged.path(), &dir)?;
    }
    eprintln!("Installed signed ffxivk {tag}");
    Ok(())
}

fn unpack(tag: &str, package: &[u8], dir: &Path) -> Result<()> {
    let root = format!("ffxivk-{tag}");
    let mut archive = tar::Archive::new(GzDecoder::new(package).take(128 * 1024 * 1024));
    // Pick regular files by their exact paths. No links, permissions or other paths from the tar.
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?;
        let Some(name) = [
            D3D11,
            COMPILER,
            CHECK,
            "version.json",
            "LICENSE",
            "licenses/dxbc-spirv.txt",
            "licenses/JetBrainsMono-OFL.txt",
        ]
        .into_iter()
        .find(|name| path == Path::new(&root).join(name)) else {
            continue;
        };
        ensure!(
            entry.header().entry_type().is_file() && entry.size() > 0,
            "Invalid {name}"
        );
        let output = dir.join(name);
        if name.starts_with("licenses/") {
            fs::create_dir_all(dir.join("licenses"))?;
        }
        let mut file = fs::File::create_new(output)?;
        let size = io::copy(&mut entry, &mut file)?;
        ensure!(size == entry.size(), "Incomplete {name}");
    }
    let installed = Installed::inspect(dir, &Pair::read(dir)?)?;
    ensure!(installed.tag == tag, "ffxivk package does not match {tag}");
    fs::set_permissions(dir.join(CHECK), fs::Permissions::from_mode(0o755))?;
    fs::write(dir.join("release.json"), serde_json::to_vec(&installed)?)?;
    Ok(())
}
