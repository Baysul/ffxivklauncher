//! What the player chose. `~/.config/ffxivk-launcher/settings.json`, written atomically.
use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::Write as _,
    os::unix::fs::DirBuilderExt as _,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// The backgrounds, in the order of `backdrops::BACKDROPS`.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum Art {
    WhiteMage,
    Chocobos,
    Dragon,
    Manacutters,
    RedMage,
    Monks,
    SinEater,
    Yshtola,
    Alisaie,
    Alphinaud,
    Viper,
    Graha,
    Warrior,
    BlackMage,
    Astrologian,
    Dragoon,
    Samurai,
    Zenos,
    DarkKnight,
    Thancred,
    Paladin,
    Venat,
    Krile,
    #[default]
    Erenville,
}

/// Where the window's colours come from.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum Theme {
    Light,
    Dark,
    #[default]
    Background,
}

/// An environment variable for Proton and the game.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct Variable {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub game_dir: Option<PathBuf>,
    /// The folder of the Proton build.
    pub proton: Option<PathBuf>,
    pub use_fallback: bool,
    pub overlay: bool,
    /// None: on if it is installed.
    pub game_performance: Option<bool>,
    /// AMD's upscaler in place of NVIDIA's, if the renderer has it.
    pub fsr: bool,
    /// An image between every two that the game draws. Only with `fsr`.
    pub frame_generation: bool,
    /// Effects of the player's own ReShade.
    pub reshade: bool,
    pub art: Art,
    pub theme: Theme,
    pub still_art: bool,
    /// The last Square Enix ID, if "Remember me" was on. Its password is in the keyring.
    pub account: Option<String>,
    /// None: use the default from `xivlauncher::defaults`.
    pub steam: Option<bool>,
    /// None: as in XIVLauncher.
    pub dalamud: Option<bool>,
    /// Without what `plugins` does.
    pub slow_plugins: bool,
    /// For a profiler, see `profiling`.
    pub plugin_names: bool,
    pub renderer_dir: Option<PathBuf>,
    /// As the player typed them, also those that do nothing, see `variables`.
    pub variables: Vec<Variable>,
    /// "de". None: as the desktop says.
    pub language: Option<String>,
}

/// The defaults if there is no file. A file that cannot be understood is kept as `settings.json.bad`.
pub fn load() -> Settings {
    let path = file();
    let Ok(data) = fs::read(&path) else {
        return Settings::default();
    };
    serde_json::from_slice(&data).unwrap_or_else(|error| {
        eprintln!("The settings cannot be read: {error}");
        let _ = fs::rename(&path, path.with_extension("json.bad"));
        Settings::default()
    })
}

pub fn save(settings: &Settings) -> Result<()> {
    write(&file(), &serde_json::to_vec_pretty(settings)?).context("The settings cannot be saved")
}

fn file() -> PathBuf {
    config_dir().join("settings.json")
}

/// Replaces a file as a whole. Only the player can read it.
pub(crate) fn write(path: &Path, data: &[u8]) -> Result<()> {
    // If the player made it a link, for example to a folder with all settings, it stays one.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = path.parent().context("no folder")?;
    create_dir(dir)?;
    let mut new = NamedTempFile::new_in(dir)?;
    new.write_all(data)?;
    new.as_file().sync_all()?;
    new.persist(&path)?;
    Ok(())
}

/// Creates a folder that only the player can open.
pub(crate) fn create_dir(dir: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .with_context(|| format!("{} cannot be created", dir.display()))
}

fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("ffxivk-launcher")
}

/// For the log and what we have to remember about files.
pub(crate) fn data_dir() -> PathBuf {
    data_home().join("ffxivk-launcher")
}

pub(crate) fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("ffxivk-launcher")
}

pub(crate) fn data_home() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

fn xdg(variable: &str, default: &str) -> PathBuf {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home().join(default))
}

pub(crate) fn home() -> PathBuf {
    // Also finds the folder in the list of users if HOME is not set.
    env::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}
