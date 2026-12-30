//! Has the game wait for the first plugins when it starts. With a hundred plugins, Dalamud then keeps it from drawing for 20 to
//! 25 seconds. A plugin that changes the title screen has to be there before that, or the title stays black for so long.
use crate::{renderer, settings, xivlauncher};
use anyhow::{Context as _, Result, ensure};
use std::{collections::BTreeMap, fs, io::ErrorKind, ops::Range, path::Path};

/// "Wait for plugins before game loads" in Dalamud's settings.
const WAIT: &str = "\"IsResumeGameAfterPluginLoad\"";

/// Prepares Dalamud, and returns the variables for the game.
pub fn environment(is_wanted: bool) -> BTreeMap<String, String> {
    let config = xivlauncher::storage().join("dalamudConfig.json");
    let waits = set_wait(&config, is_wanted).unwrap_or_else(|error| {
        // That is no reason not to play.
        eprintln!("Dalamud's settings stay as they are: {error:#}");
        false
    });
    // This saves about two seconds. Only with the wait, because the game would be at its title before that plugin otherwise.
    let fast = (is_wanted && waits).then(|| ("FFXIVK_FAST_MODULES".into(), "on".into()));
    // Not `DOTNET_gcServer`: with it, the plugins load 7 seconds sooner, but in the game .NET then stops all threads 12 to 16
    // times a second to free memory, instead of 2 or 3 times.
    fast.into_iter().collect()
}

/// Turns Dalamud's option on, or off again if it was us who turned it on. Returns whether it is on for certain.
fn set_wait(config: &Path, is_wanted: bool) -> Result<bool> {
    // It is there as long as the option is on because of us.
    let ours = settings::data_dir().join("dalamud-waits");
    if !is_wanted && !ours.exists() {
        return Ok(false);
    }
    let text = match fs::read_to_string(config) {
        Ok(text) => text,
        // Dalamud was never started.
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error).context("They cannot be read"),
    };
    let found = find(&text);
    if let Some((place, is_on)) = &found
        && *is_on != is_wanted
    {
        // Dalamud writes all of its settings from time to time, and one of us would undo what the other wrote.
        ensure!(!renderer::is_game_running(None)?, "The game is running");
        if is_wanted {
            settings::write(&ours, b"")?;
        }
        let new = format!("{}{is_wanted}{}", &text[..place.start], &text[place.end..]);
        if let Err(error) = replace(config, &new) {
            if is_wanted {
                fs::remove_file(&ours)?;
            }
            return Err(error).context("They cannot be written");
        }
    }
    if !is_wanted {
        fs::remove_file(ours)?;
    }
    Ok(is_wanted && found.is_some())
}

fn replace(config: &Path, text: &str) -> Result<()> {
    let permissions = fs::metadata(config)?.permissions();
    settings::write(config, text.as_bytes())?;
    // It is written by now, and Dalamud can also use it if only the player can read it.
    let _ = fs::set_permissions(config, permissions);
    Ok(())
}

/// Where the option's value is, and whether it is on. The rest of the file belongs to Dalamud, so it is not read as JSON and
/// written again.
fn find(text: &str) -> Option<(Range<usize>, bool)> {
    let mut found = text.match_indices(WAIT);
    let (at, _) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let value = text[at + WAIT.len()..].trim_start().strip_prefix(':')?;
    let value = value.trim_start();
    let start = text.len() - value.len();
    let is_on = value.starts_with("true");
    let word = if is_on { "true" } else { "false" };
    value
        .starts_with(word)
        .then(|| (start..start + word.len(), is_on))
}
