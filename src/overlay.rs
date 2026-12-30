//! The key that opens ffxivk's own overlay in the game.
//!
//! It is in `ffxivk.settings`, beside the renderer's log, with a `name=value` in each line. The overlay writes that file too, when
//! the player changes something in the game. So the key is only kept there, and the other lines stay as they are.
use crate::{renderer, settings};
use anyhow::{Context as _, Result};
use gpui::Keystroke;
use std::{fs, io::ErrorKind, path::PathBuf};

/// ffxivk's own choice without the file: `Key::USUAL` in its `choices.rs`.
pub const USUAL: &str = "Ctrl+F11";

fn file() -> PathBuf {
    renderer::log_file().with_extension("settings")
}

fn value(line: &str) -> Option<&str> {
    line.trim().strip_prefix("key=")
}

/// Reads as ffxivk does: the last line counts, and what it would not understand does not.
pub fn key() -> String {
    let text = fs::read_to_string(file()).unwrap_or_default();
    let mut keys = text.lines().rev().filter_map(value);
    keys.find(|key| is_usable(key)).unwrap_or(USUAL).into()
}

pub fn set_key(key: &str) -> Result<()> {
    let path = file();
    let old = match fs::read_to_string(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        text => text.with_context(|| path.display().to_string())?,
    };
    let others = old.lines().filter(|line| value(line).is_none());
    let new: String = others
        .chain([format!("key={key}").as_str()])
        .flat_map(|line| [line, "\n"])
        .collect();
    settings::write(&path, new.as_bytes())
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
