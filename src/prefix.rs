//! The Proton prefix: the Windows folders and the registry that the game runs in. XIVLauncher uses the same one.
//!
//! A reset never deletes anything. Plugins keep things in there that cannot be made again, such as the keys of sync services. So
//! the prefix only gets another name beside the new one, and can come back.
use crate::{renderer, settings::Variable, xivlauncher};
use anyhow::{Context as _, Result, bail};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// Between the name of the prefix and the date at which it was put aside.
const ASIDE: &str = "-before-";

/// One that was put aside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Old {
    pub dir: PathBuf,
    /// "2027-01-01"
    pub date: String,
}

/// The game is running in it. The player can end that, unlike other reasons.
#[derive(Debug)]
pub struct InUse;

impl std::fmt::Display for InUse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The game is running")
    }
}

impl std::error::Error for InUse {}

/// As the helper finds it: XIVLauncher knows `PROTONPREFIX`, and the player can have set it here, too.
pub fn dir(variables: &[Variable]) -> PathBuf {
    const NAME: &str = "PROTONPREFIX";
    let own = variables.iter().rev().find(|one| one.name == NAME);
    let own = own.map(|own| PathBuf::from(&own.value));
    own.or_else(|| env::var_os(NAME).map(PathBuf::from))
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| xivlauncher::storage().join("protonprefix"))
}

/// The newest one that was put aside.
pub fn old(prefix: &Path) -> Option<Old> {
    let start = format!("{}{ASIDE}", prefix.file_name()?.to_str()?);
    let entries = fs::read_dir(prefix.parent()?).ok()?.flatten();
    let found = entries.filter_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        let time = name.strip_prefix(&start)?.to_owned();
        entry.path().is_dir().then(|| (time, entry.path()))
    });
    // The names begin with the year, so the last one is the newest.
    let (time, dir) = found.max()?;
    let date = time.split('_').next().unwrap_or_default().to_owned();
    Some(Old { dir, date })
}

/// Puts the prefix aside. Proton makes a new one when the game starts.
pub fn reset(prefix: &Path) -> Result<()> {
    ensure_unused()?;
    put_aside(prefix)?;
    // XIVLauncher leaves an empty folder, too.
    fs::create_dir_all(prefix).with_context(|| prefix.display().to_string())
}

/// Puts an old one back in place. The one that is there now gets its own date, so this can be undone in the same way.
pub fn restore(prefix: &Path, old: &Path) -> Result<()> {
    ensure_unused()?;
    // The game was not started since the reset, so there is nothing in it. This fails if there is.
    let is_empty = fs::remove_dir(prefix).is_ok();
    let now = if is_empty { None } else { put_aside(prefix)? };
    let result = rename(old, prefix);
    if let (Err(_), Some(now)) = (&result, now) {
        // The player keeps what was there before.
        rename(&now, prefix)?;
    }
    result
}

fn ensure_unused() -> Result<()> {
    if renderer::is_game_running(None)? {
        bail!(InUse);
    }
    Ok(())
}

/// The new name, or none if there is no prefix.
fn put_aside(prefix: &Path) -> Result<Option<PathBuf>> {
    let name = prefix.file_name().context("The prefix has no name")?;
    let time = jiff::Zoned::now().strftime("%Y-%m-%d_%H-%M-%S");
    let aside = prefix.with_file_name(format!("{}{ASIDE}{time}", name.to_string_lossy()));
    // It can also be a link to another disk, and then only the link gets the new name.
    if fs::symlink_metadata(prefix).is_err() {
        return Ok(None);
    }
    rename(prefix, &aside)?;
    Ok(Some(aside))
}

/// Never replaces anything.
fn rename(from: &Path, to: &Path) -> Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        // Not every file system can promise that.
        Err(rustix::io::Errno::INVAL) if !fs::exists(to)? => fs::rename(from, to),
        Err(error) => Err(error.into()),
    }
    .with_context(|| format!("{} cannot be renamed", from.display()))
}
