//! What ffxivk's own overlay can change in the game, too, and the key that opens it.
//!
//! It is in `ffxivk.settings`, beside the renderer's log, with a `name=value` in each line. The overlay writes that file too, when
//! the player changes something in the game. So all of this is only kept there, and only the lines that change are replaced.
use crate::{methods::Upscaler, renderer, settings, text::t};
use anyhow::{Context as _, Result};
use gpui::{Keystroke, SharedString};
use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

/// ffxivk's own choice without the file: `Key::USUAL` in its `choices.rs`.
pub const USUAL: &str = "Ctrl+F11";

fn file() -> PathBuf {
    renderer::log_file().with_extension("settings")
}

/// Something with a few values, as ffxivk's `choices.rs` names them.
pub trait Choice: Copy + PartialEq + 'static {
    /// Each with its name in the file.
    const ALL: &'static [(Self, &'static str)];

    fn name(self) -> &'static str {
        let known = Self::ALL.iter().find(|(value, _)| *value == self);
        known.map_or("", |(_, name)| name)
    }

    /// The name in the launcher.
    fn label(self) -> SharedString {
        self.name().into()
    }
}

/// How large the scene is drawn before FSR makes it as large as the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Auto,
    Native,
    Quality,
    Balanced,
    Performance,
    Ultra,
}

impl Choice for Preset {
    const ALL: &'static [(Self, &'static str)] = &[
        (Self::Auto, "auto"),
        (Self::Native, "native"),
        (Self::Quality, "quality"),
        (Self::Balanced, "balanced"),
        (Self::Performance, "performance"),
        (Self::Ultra, "ultra"),
    ];

    fn label(self) -> SharedString {
        match self {
            Self::Auto => t!("preset-auto"),
            Self::Native => t!("preset-native"),
            Self::Quality => t!("preset-quality"),
            Self::Balanced => t!("preset-balanced"),
            Self::Performance => t!("preset-performance"),
            Self::Ultra => t!("preset-ultra"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Generator {
    Amd,
    Apex,
}

impl Choice for Generator {
    const ALL: &'static [(Self, &'static str)] = &[(Self::Amd, "amd"), (Self::Apex, "apex")];

    fn label(self) -> SharedString {
        match self {
            Self::Amd => "AMD".into(),
            Self::Apex => "Apex".into(),
        }
    }
}

impl Choice for bool {
    const ALL: &'static [(Self, &'static str)] = &[(true, "on"), (false, "off")];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    pub upscaler: Upscaler,
    pub preset: Preset,
    /// Frames in between. The launcher's own setting has to be on, too.
    pub generation: bool,
    pub generator: Generator,
    pub anti_lag: bool,
}

/// ffxivk's own choices without the file: `KEPT` in its `choices.rs`.
impl Default for Choices {
    fn default() -> Self {
        Self {
            upscaler: Upscaler::Fsr4,
            preset: Preset::Auto,
            generation: true,
            generator: Generator::Amd,
            anti_lag: false,
        }
    }
}

impl Choices {
    /// Takes back what is different in `now`, except for what is something else again.
    pub fn without(self, before: Self, now: Self) -> Self {
        fn one<T: PartialEq>(current: T, before: T, now: T) -> T {
            if current == now { before } else { current }
        }
        Self {
            upscaler: one(self.upscaler, before.upscaler, now.upscaler),
            preset: one(self.preset, before.preset, now.preset),
            generation: one(self.generation, before.generation, now.generation),
            generator: one(self.generator, before.generator, now.generator),
            anti_lag: one(self.anti_lag, before.anti_lag, now.anti_lag),
        }
    }

    const fn lines() -> [&'static str; 5] {
        ["upscaler", "preset", "generation", "generator", "antilag"]
    }

    fn values(&self) -> [String; 5] {
        [
            self.upscaler.name(),
            self.preset.name().into(),
            self.generation.name().into(),
            self.generator.name().into(),
            self.anti_lag.name().into(),
        ]
    }
}

fn value<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    line.trim().strip_prefix(name)?.strip_prefix('=')
}

/// Reads as ffxivk does: the last line counts, and what it would not understand does not.
fn last<T>(text: &str, name: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
    let mut values = text.lines().rev().filter_map(|line| value(line, name));
    values.find_map(read)
}

pub fn key() -> String {
    let text = fs::read_to_string(file()).unwrap_or_default();
    let usable = |key: &str| is_usable(key).then(|| key.to_owned());
    last(&text, "key", usable).unwrap_or_else(|| USUAL.into())
}

pub fn choices() -> Choices {
    fn read<T: Choice>(text: &str, name: &str, usual: T) -> T {
        let known = |value: &str| {
            let mut all = T::ALL.iter();
            all.find(|(_, name)| *name == value).map(|(one, _)| *one)
        };
        last(text, name, known).unwrap_or(usual)
    }
    let text = fs::read_to_string(file()).unwrap_or_default();
    let usual = Choices::default();
    let [upscaler, preset, generation, generator, anti_lag] = Choices::lines();
    Choices {
        upscaler: last(&text, upscaler, Upscaler::read).unwrap_or(usual.upscaler),
        preset: read(&text, preset, usual.preset),
        generation: read(&text, generation, usual.generation),
        generator: read(&text, generator, usual.generator),
        anti_lag: read(&text, anti_lag, usual.anti_lag),
    }
}

pub fn set_key(key: &str) -> Result<()> {
    write(&[("key", key.into())])
}

/// Writes down what is different.
pub fn change(before: &Choices, now: &Choices) -> Result<()> {
    let values = before.values().into_iter().zip(now.values());
    let lines = Choices::lines().into_iter().zip(values);
    let new: Vec<_> = lines
        .filter(|(_, (before, now))| before != now)
        .map(|(name, (_, now))| (name, now))
        .collect();
    if new.is_empty() {
        return Ok(());
    }
    write(&new)
}

/// Replaces these lines, or adds them.
fn write(new: &[(&str, String)]) -> Result<()> {
    // The key and a choice can be saved at the same time.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let path = file();
    let old = match fs::read_to_string(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        text => text.with_context(|| path.display().to_string())?,
    };
    let is_new = |line: &str| new.iter().any(|(name, _)| value(line, name).is_some());
    let others = old.lines().filter(|line| !is_new(line)).map(str::to_owned);
    let new = new.iter().map(|(name, value)| format!("{name}={value}"));
    let text: String = others
        .chain(new)
        .flat_map(|line| [line, "\n".into()])
        .collect();
    settings::write(&path, text.as_bytes())
}

/// The pressed key as ffxivk writes it, for example "Ctrl+Shift+F5". None if it cannot be the one.
pub fn name(pressed: &Keystroke) -> Option<String> {
    let held = pressed.modifiers;
    if held.platform {
        return None;
    }
    let key = match pressed.key.as_str() {
        "insert" => "Insert".into(),
        "delete" => "Delete".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "PageUp".into(),
        "pagedown" => "PageDown".into(),
        "pause" => "Pause".into(),
        "scroll_lock" => "ScrollLock".into(),
        // Letters, digits and F1 to F24.
        key => key.to_ascii_uppercase(),
    };
    let held = [
        (held.control, "Ctrl+"),
        (held.alt, "Alt+"),
        (held.shift, "Shift+"),
    ];
    let mut name: String = held
        .into_iter()
        .filter_map(|(is_held, name)| is_held.then_some(name))
        .collect();
    name.push_str(&key);
    is_usable(&name).then_some(name)
}

/// The same rules as in ffxivk's `Key::can_be`: it has a name there, nobody types with it, and it does not close the window.
fn is_usable(key: &str) -> bool {
    let (held, key) = key.rsplit_once('+').unwrap_or(("", key));
    let mut held = held.split('+').filter(|name| !name.is_empty());
    let (mut control, mut alt) = (false, false);
    let is_known = held.all(|name| {
        control |= name == "Ctrl";
        alt |= name == "Alt";
        matches!(name, "Ctrl" | "Alt" | "Shift")
    });
    is_known
        && match key {
            "Insert" | "Delete" | "Home" | "End" | "PageUp" | "PageDown" | "Pause"
            | "ScrollLock" => true,
            "F4" => !alt,
            "\\" => control || alt,
            _ => match key.as_bytes() {
                [b'A'..=b'Z' | b'0'..=b'9'] => control || alt,
                _ => (1..=24).any(|number| key == format!("F{number}")),
            },
        }
}
