//! What XIVLauncher already knows. Read only.
use crate::{proton, settings};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default)]
pub struct Defaults {
    pub game_dir: Option<PathBuf>,
    pub proton: Option<PathBuf>,
    pub account: Option<String>,
    pub steam: Option<bool>,
    /// None: XIVLauncher has no setting for it, and then uses Dalamud.
    pub dalamud: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Account {
    user_name: String,
    use_otp: bool,
    use_steam_service_account: bool,
}

/// XIVLauncher's folder. If there is none yet, where the current XIVLauncher would create it.
pub fn storage() -> PathBuf {
    let old = settings::home().join(".xlcore");
    if old.is_dir() {
        return old;
    }
    settings::data_home().join("dev.goats.xivlauncher")
}

/// Dalamud's logs and crash reports, and XIVLauncher's own.
pub fn logs() -> PathBuf {
    storage().join("logs")
}

pub fn defaults() -> Defaults {
    let storage = storage();
    let ini = read(&storage.join("launcher.ini"));
    let value = |key: &str| {
        ini.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(name, _)| name.trim() == key)
            .map(|(_, value)| value.trim())
            .filter(|value| !value.is_empty())
    };
    let game_dir = value("GamePath")
        .map(PathBuf::from)
        .into_iter()
        .chain(steam_game_dirs())
        .find(|dir| is_game_dir(dir));
    let account = account(
        &read(&storage.join("accounts.json")),
        value("CurrentAccountId"),
    );
    Defaults {
        proton: proton(value),
        // C# writes "True", but XIVLauncher also reads other spellings.
        dalamud: value("DalamudEnabled").and_then(|on| on.to_ascii_lowercase().parse().ok()),
        steam: account
            .as_ref()
            .map(|account| account.use_steam_service_account)
            .or_else(|| game_dir.as_deref().map(in_steam_library)),
        account: account.map(|account| account.user_name),
        game_dir,
    }
}

/// Whether this is a game folder: has `game/ffxiv_dx11.exe` and `game/ffxivgame.ver`.
pub fn is_game_dir(dir: &Path) -> bool {
    let game = dir.join("game");
    game.join("ffxiv_dx11.exe").is_file() && game.join("ffxivgame.ver").is_file()
}

/// Empty if it is not there. The files can start with a byte order mark.
fn read(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.trim_start_matches('\u{feff}').to_owned()
}

/// The account that XIVLauncher would offer: the only one, or the one that its settings name.
fn account(json: &str, current: Option<&str>) -> Option<Account> {
    let mut accounts: Vec<Account> = serde_json::from_str(json).unwrap_or_default();
    let index = match accounts.len() {
        1 => 0,
        _ => accounts.iter().position(|account| {
            // XIVLauncher builds this name in C#, which writes "True" and "False".
            let flag = |on| if on { "True" } else { "False" };
            let (otp, steam) = (account.use_otp, account.use_steam_service_account);
            current
                == Some(&format!(
                    "{}-{}-{}",
                    account.user_name,
                    flag(otp),
                    flag(steam)
                ))
        })?,
    };
    Some(accounts.swap_remove(index)).filter(|account| !account.user_name.is_empty())
}

/// XIVLauncher stores the name of the folder, or a path if the player gave one.
fn proton<'a>(value: impl Fn(&str) -> Option<&'a str>) -> Option<PathBuf> {
    let kind = value("RB_WineStartupType")?;
    let wanted = match kind {
        "Proton" => value("RB_ProtonVersion")?,
        "Custom" => value("RB_WineBinaryPath")?,
        _ => return None,
    };
    let path = fs::canonicalize(wanted).ok().filter(|_| kind == "Custom");
    let same = |build: &proton::Proton| match &path {
        Some(path) => fs::canonicalize(&build.dir).is_ok_and(|dir| dir == *path),
        None => build.dir.file_name().is_some_and(|name| name == wanted),
    };
    let builds = proton::installed();
    let found = builds.iter().find(|build| same(build));
    let found = found.or_else(|| builds.iter().find(|build| build.name == wanted));
    found.map(|build| build.dir.clone())
}

fn steam_game_dirs() -> impl Iterator<Item = PathBuf> {
    proton::steam_libraries().into_iter().flat_map(|library| {
        [
            "FINAL FANTASY XIV Online",
            "FINAL FANTASY XIV - A Realm Reborn",
        ]
        .map(|name| library.join("steamapps/common").join(name))
    })
}

fn in_steam_library(game_dir: &Path) -> bool {
    let Ok(game_dir) = fs::canonicalize(game_dir) else {
        return false;
    };
    proton::steam_libraries().iter().any(|library| {
        fs::canonicalize(library.join("steamapps/common"))
            .is_ok_and(|dir| game_dir.starts_with(dir))
    })
}
