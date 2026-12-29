//! The renderer's files.
//!
//! `d3d11.dll` makes the game use ffxivk, so it is the last file to arrive and the first to go.
//! Whatever interrupts us, the game then finds both files or uses DXVK.
use crate::{settings, xivlauncher};
use anyhow::{Context as _, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use tempfile::{Builder, NamedTempFile, TempPath};

const D3D11: &str = "d3d11.dll";
const COMPILER: &str = "ffxivk_dxbc.dll";
/// AMD's library for FSR. We never put it there: it may not be passed on.
pub const UPSCALER: &str = "amd_fidelityfx_upscaler_vk.dll";
/// The start of the names of our unfinished files in the game folder.
const UNFINISHED: &str = ".ffxivk-launcher-";
/// The end of the name of a file that is looked at once more before it is deleted.
const ASIDE: &str = ".ffxivk-launcher-aside";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// ffxivk can draw the installed game. The version is shown as 2026.11.25.
    Ready {
        game_version: String,
        /// The name of the build, if it has one.
        build: Option<String>,
        fsr: Fsr,
    },
    /// ffxivk does not recognize this game version.
    Unsupported {
        game_version: String,
    },
    Missing,
    /// The game folder has a `d3d11.dll` that is not ours.
    Foreign,
}

/// Whether the game can have FSR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fsr {
    Ready,
    /// Nobody has tested it with this build.
    Untested,
    /// AMD's library is not beside the game's program.
    NoLibrary,
}

impl Fsr {
    fn look(version: Option<&Version>, game: &Path) -> Self {
        let has_library = || {
            let entries = fs::read_dir(game).into_iter().flatten().flatten();
            entries
                .into_iter()
                .any(|entry| entry.file_name().eq_ignore_ascii_case(UPSCALER))
        };
        if !version.is_some_and(|version| version.fsr) {
            Self::Untested
        } else if has_library() {
            Self::Ready
        } else {
            Self::NoLibrary
        }
    }
}

/// `version.json` beside the renderer, from `scripts/stage-renderer.sh`.
#[derive(Deserialize)]
struct Version {
    name: String,
    /// The tests with FSR passed.
    fsr: bool,
    /// The SHA-256 of the `d3d11.dll` that this is about.
    d3d11: String,
}

impl Version {
    /// None if there is none, or if it is about another file.
    fn read(dir: &Path, pair: &Pair) -> Option<Self> {
        let data = fs::read(dir.join("version.json")).ok()?;
        let version: Self = serde_json::from_slice(&data).ok()?;
        (version.d3d11 == sha256(&pair.d3d11)).then_some(version)
    }
}

/// Can take a second: run it in the background. The folder has to be a game folder.
pub fn state(renderer_dir: Option<&Path>, game_dir: &Path) -> State {
    let renderer_dir = folder(renderer_dir);
    let game = game_dir.join("game");
    let source = Pair::read(&renderer_dir);
    let recorded = Record::load();
    if let Ok(found) = Found::read(&game)
        && found.is_foreign(&recorded, source.as_ref().ok())
    {
        return State::Foreign;
    }
    let Ok(source) = source else {
        return State::Missing;
    };
    // "2026.11.25.0000.0000"
    let version = fs::read_to_string(game.join("ffxivgame.ver")).unwrap_or_default();
    let game_version = version
        .trim()
        .split('.')
        .take(3)
        .collect::<Vec<_>>()
        .join(".");
    if recognizes(&renderer_dir, &game.join("ffxiv_dx11.exe")) {
        let version = Version::read(&renderer_dir, &source);
        State::Ready {
            game_version,
            fsr: Fsr::look(version.as_ref(), &game),
            build: version.map(|version| version.name),
        }
    } else {
        State::Unsupported { game_version }
    }
}

/// What `prepare` did.
pub struct Prepared {
    pub environment: BTreeMap<String, String>,
    /// The game folder has a file that is not ours, so nothing was put there.
    pub foreign: bool,
}

/// Puts the files in place, or removes ours for the fallback.
///
/// If the game folder has a `d3d11.dll` that is not ours, or ffxivk is not installed, this is no error:
/// the game starts without ffxivk.
///
/// `fsr`: the player wants it. It is only turned on if it is ready.
pub fn prepare(
    renderer_dir: Option<&Path>,
    game_dir: &Path,
    fallback: bool,
    fsr: bool,
) -> Result<Prepared> {
    ensure!(
        xivlauncher::is_game_dir(game_dir),
        "{} is not a game folder",
        game_dir.display()
    );
    let game = game_dir.join("game");
    settings::create_dir(&settings::data_dir())?;
    // Two launchers must not do this at the same time.
    let lock = fs::File::create(settings::data_dir().join("renderer.lock"))?;
    lock.lock()?;

    let renderer_dir = folder(renderer_dir);
    let source = match fallback {
        true => None,
        false => Pair::read(&renderer_dir).ok(),
    };
    let mut record = Record::load();
    clean_up(&game, &record)?;
    let found = Found::read(&game)?;
    let mut environment = BTreeMap::new();
    if fallback {
        // Also holds if a copy of ffxivk is there that the player put there.
        environment.insert("FFXIVK".into(), "dxvk".into());
    }
    if found.is_foreign(&record, source.as_ref()) {
        // Nothing is touched. Our compiler can be left over beside a new `d3d11.dll`, and does nothing.
        return Ok(Prepared {
            environment,
            foreign: true,
        });
    }
    let mut foreign = false;
    match source {
        Some(source) => {
            if !found.is(&source) {
                ensure_not_running(&game)?;
                foreign = !install(&source, &found, &game, &mut record)
                    .context("The renderer cannot be put into the game folder")?;
            }
            if !foreign {
                environment.insert("FFXIVK_LOG".into(), log());
                let version = Version::read(&renderer_dir, &source);
                let fsr = fsr && Fsr::look(version.as_ref(), &game) == Fsr::Ready;
                let fsr = if fsr { "on" } else { "off" };
                environment.insert("FFXIVK_FSR".into(), fsr.into());
            }
        }
        None => {
            let ours = found.ours(&record);
            if !ours.is_empty() {
                ensure_not_running(&game)?;
                foreign = !remove(&ours, &record)
                    .context("The renderer cannot be removed from the game folder")?;
            }
        }
    }
    Ok(Prepared {
        environment,
        foreign,
    })
}

/// The path as the game sees it: Proton has the whole file system in drive Z.
fn log() -> String {
    let path = settings::data_dir().join("ffxivk.log");
    format!("Z:{}", path.to_string_lossy().replace('/', "\\"))
}

fn folder(renderer_dir: Option<&Path>) -> PathBuf {
    renderer_dir.map_or_else(
        || settings::data_home().join("ffxivk/renderer"),
        Path::to_path_buf,
    )
}

/// The two files to install. They are held in memory, so that what is copied is what was recorded.
struct Pair {
    d3d11: Vec<u8>,
    compiler: Vec<u8>,
}

impl Pair {
    fn read(dir: &Path) -> Result<Self> {
        let read = |name| {
            let path = dir.join(name);
            let data = fs::read(&path).with_context(|| path.display().to_string())?;
            ensure!(data.starts_with(b"MZ"), "{} is damaged", path.display());
            Ok(data)
        };
        Ok(Self {
            d3d11: read(D3D11)?,
            compiler: read(COMPILER)?,
        })
    }
}

/// A file in the game folder with the name of one of ours.
struct Existing {
    path: PathBuf,
    /// None for a link or a folder. We only put files there.
    sha256: Option<String>,
}

impl Existing {
    fn read(path: &Path) -> Result<Self> {
        let sha256 = match fs::symlink_metadata(path)?.is_file() {
            true => Some(sha256(&fs::read(path)?)),
            false => None,
        };
        let path = path.to_path_buf();
        Ok(Self { path, sha256 })
    }
}

struct Found {
    d3d11: Vec<Existing>,
    compiler: Vec<Existing>,
}

impl Found {
    /// Windows and Wine do not tell small letters from capitals in names.
    fn read(game: &Path) -> Result<Self> {
        let (mut d3d11, mut compiler) = (Vec::new(), Vec::new());
        let entries = fs::read_dir(game).with_context(|| game.display().to_string())?;
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let list = if name.eq_ignore_ascii_case(D3D11) {
                &mut d3d11
            } else if name.eq_ignore_ascii_case(COMPILER) {
                &mut compiler
            } else {
                continue;
            };
            list.push(Existing::read(&entry.path())?);
        }
        Ok(Self { d3d11, compiler })
    }

    /// `d3d11.dll` first: that is the order to remove them in.
    fn all(&self) -> impl Iterator<Item = &Existing> {
        self.d3d11.iter().chain(&self.compiler)
    }

    /// Whether one of them is neither recorded nor the same as what would be put there.
    fn is_foreign(&self, record: &Record, source: Option<&Pair>) -> bool {
        let same = source.is_some_and(|source| self.is(source));
        // Without the renderer or for the fallback, only the file that draws counts.
        let files: Vec<&Existing> = match source {
            Some(_) => self.all().collect(),
            None => self.d3d11.iter().collect(),
        };
        !same && files.iter().any(|file| !record.has(file))
    }

    /// Whether the two files are in place already, no matter who put them there.
    fn is(&self, source: &Pair) -> bool {
        let same = |found: &[Existing], data: &[u8]| match found {
            [file] => file
                .sha256
                .as_ref()
                .is_some_and(|hash| *hash == sha256(data)),
            _ => false,
        };
        same(&self.d3d11, &source.d3d11) && same(&self.compiler, &source.compiler)
    }

    fn ours(&self, record: &Record) -> Vec<&Existing> {
        self.all().filter(|file| record.has(file)).collect()
    }
}

/// The SHA-256 of every file that we put into a game folder. Not the folders, which can move.
#[derive(Default, Deserialize, Serialize)]
struct Record {
    sha256: BTreeSet<String>,
}

impl Record {
    fn file() -> PathBuf {
        settings::data_dir().join("renderer.json")
    }

    /// Without the record nothing is ours, so nothing is overwritten.
    fn load() -> Self {
        let data = fs::read(Self::file()).unwrap_or_default();
        serde_json::from_slice(&data).unwrap_or_default()
    }

    fn has(&self, file: &Existing) -> bool {
        file.sha256
            .as_ref()
            .is_some_and(|hash| self.sha256.contains(hash))
    }
}

fn sha256(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// False if another program put its own file there meanwhile. That one stays.
fn install(source: &Pair, found: &Found, game: &Path, record: &mut Record) -> Result<bool> {
    // First everything that can fail for want of space.
    let compiler = write_beside(game, &source.compiler)?;
    let d3d11 = write_beside(game, &source.d3d11)?;
    record.sha256.insert(sha256(&source.compiler));
    record.sha256.insert(sha256(&source.d3d11));
    settings::write(&Record::file(), &serde_json::to_vec_pretty(record)?)?;

    if !remove(&found.all().collect::<Vec<_>>(), record)? {
        return Ok(false);
    }
    // Fails if there is a file again by now: that one is not ours.
    let compiler_path = game.join(COMPILER);
    compiler.persist_noclobber(&compiler_path)?;
    if let Err(error) = d3d11.persist_noclobber(game.join(D3D11)) {
        let _ = fs::remove_file(compiler_path);
        return Err(error.into());
    }
    fs::File::open(game)?.sync_all()?;
    Ok(true)
}

fn write_beside(game: &Path, data: &[u8]) -> Result<NamedTempFile> {
    use std::{io::Write as _, os::unix::fs::PermissionsExt as _};
    let mut file = Builder::new()
        .prefix(UNFINISHED)
        .permissions(fs::Permissions::from_mode(0o644))
        .tempfile_in(game)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    Ok(file)
}

/// Removes files of ours. False if one of them was replaced since it was read: that one stays.
fn remove(files: &[&Existing], record: &Record) -> Result<bool> {
    for file in files {
        let mut aside = file.path.clone().into_os_string();
        aside.push(ASIDE);
        let aside = PathBuf::from(aside);
        match fs::rename(&file.path, &aside) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            result => result.with_context(|| file.path.display().to_string())?,
        }
        if !settle(&aside, &file.path, record)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Deletes a file that was moved aside if it is ours. Otherwise puts it back and returns false.
/// Nobody else knows its new name, so it cannot be replaced between the look and the end.
fn settle(aside: &Path, path: &Path, record: &Record) -> Result<bool> {
    let file = Existing::read(aside)?;
    if record.has(&file) {
        fs::remove_file(aside).with_context(|| aside.display().to_string())?;
        return Ok(true);
    }
    if let Err(error) = TempPath::try_from_path(aside)?.persist_noclobber(path) {
        // There is another one by now. Both stay.
        let _ = error.path.keep();
    }
    Ok(false)
}

/// What is left if the computer or the launcher stopped in the middle of `install` or `remove`.
fn clean_up(game: &Path, record: &Record) -> Result<()> {
    for entry in fs::read_dir(game).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(UNFINISHED) {
            let _ = fs::remove_file(entry.path());
        } else if let Some(name) = name.strip_suffix(ASIDE) {
            settle(&entry.path(), &game.join(name), record)?;
        }
    }
    Ok(())
}

/// A game that is just starting could load one old and one new file.
fn ensure_not_running(game: &Path) -> Result<()> {
    let game = fs::metadata(game)?;
    for process in fs::read_dir("/proc")?.flatten() {
        let process = process.path();
        // The names of processes that are not ours or have just ended cannot be read.
        let name = fs::read_to_string(process.join("comm")).unwrap_or_default();
        let folder = fs::metadata(process.join("cwd"));
        if name.trim() == "ffxiv_dx11.exe"
            && folder.is_ok_and(|dir| (dir.dev(), dir.ino()) == (game.dev(), game.ino()))
        {
            bail!("The game is running, and the renderer cannot be changed meanwhile");
        }
    }
    Ok(())
}

/// Asks `ffxivk-sigcheck`. Without a clear no, the answer is yes: the renderer checks the game again
/// when it starts, and leaves it to DXVK if it does not recognize it.
fn recognizes(renderer_dir: &Path, program: &Path) -> bool {
    let check = renderer_dir.join("ffxivk-sigcheck");
    if !check.is_file() {
        return true;
    }
    let child = Command::new(check)
        .arg(program)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            eprintln!("ffxivk-sigcheck cannot be started: {error}");
            return true;
        }
    };
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        match child.try_wait() {
            // No code: it was stopped by a signal.
            Ok(Some(status)) => return status.code().is_none_or(|code| code == 0),
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    true
}
