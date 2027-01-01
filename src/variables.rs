//! Environment variables of the player's, for Proton and the game.
use crate::settings::Variable;
use std::collections::BTreeMap;

/// Why a variable does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    BadName,
    /// Another one below it has the same name.
    Twice,
    /// The launcher or XIVLauncher's code needs it for something else.
    Ours,
    /// Not every DLL can be chosen, see `WineSettings.WineDLLOverrideIsValid` in XIVLauncher.
    BadOverrides,
}

/// The helper leaves these out, too: `GameStart.Reserved`. Where the prefix, Proton and the game are, and what would have Proton
/// write the game's arguments to a file, and so the session id.
const OURS: [&str; 10] = [
    "WINEPREFIX",
    "PROTONPATH",
    "PROTON_VERB",
    "PROTON_DUMP_DEBUG_COMMANDS",
    "STORE",
    "STEAM_COMPAT_DATA_PATH",
    "STEAM_COMPAT_CLIENT_INSTALL_PATH",
    "STEAM_COMPAT_INSTALL_PATH",
    "STEAM_COMPAT_MOUNTS",
    "PROTON_LOG_DIR",
];

/// `renderer::prepare` sets these from the switches in the settings, which would say something wrong otherwise.
const SWITCHES: [&str; 8] = [
    "FFXIVK",
    "FFXIVK_LOG",
    "FFXIVK_FSR",
    "FFXIVK_FRAME_GENERATION",
    "FFXIVK_UPSCALERS",
    "FFXIVK_APEX",
    "FFXIVK_ANTI_LAG",
    "FFXIVK_RESHADE",
];

pub fn trouble(all: &[Variable], at: usize) -> Option<Trouble> {
    let Variable { name, value } = all.get(at)?;
    if name.is_empty() && value.is_empty() {
        return None;
    }
    if !is_name(name) {
        Some(Trouble::BadName)
    } else if OURS.contains(&name.as_str()) || SWITCHES.contains(&name.as_str()) {
        Some(Trouble::Ours)
    } else if all[at + 1..].iter().any(|other| other.name == *name) {
        Some(Trouble::Twice)
    } else if name == "WINEDLLOVERRIDES" && !are_overrides(value) {
        Some(Trouble::BadOverrides)
    } else {
        None
    }
}

/// Those that do something.
pub fn usable(all: &[Variable]) -> BTreeMap<String, String> {
    let usable = (0..all.len()).filter(|at| trouble(all, *at).is_none());
    usable
        .map(|at| (all[at].name.clone(), all[at].value.clone()))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

/// As shells take them.
fn is_name(name: &str) -> bool {
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    name.bytes().all(is_part)
        && name
            .bytes()
            .next()
            .is_some_and(|byte| !byte.is_ascii_digit())
}

/// `WineSettings.WineDLLOverrideIsValid`: "dinput8,version=n,b;winmm=n".
fn are_overrides(value: &str) -> bool {
    const TAKEN: [&str; 6] = ["msquic", "mscoree", "d3d9", "d3d11", "d3d10core", "dxgi"];
    let is_library = |byte: u8| byte.is_ascii_alphanumeric() || b"_-.".contains(&byte);
    let is_part = |part: &str| {
        part.split_once('=').is_some_and(|(libraries, order)| {
            let libraries = libraries.strip_suffix(',').unwrap_or(libraries);
            let mut libraries = libraries.split(',');
            libraries.all(|name| !name.is_empty() && name.bytes().all(is_library))
                && matches!(order, "n,b" | "b,n" | "n" | "b" | "d" | "")
        })
    };
    let parts = value.strip_suffix(';').unwrap_or(value);
    !TAKEN.iter().any(|name| value.contains(name)) && parts.split(';').all(is_part)
}
