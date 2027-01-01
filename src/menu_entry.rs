//! Other programs, found and started through their entry in the desktop's applications menu. That works for all of them in the
//! same way, whether they come from the distribution, as a Flatpak or from the player.
use crate::settings;
use anyhow::{Context as _, Result};
use std::{
    env, fs,
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

/// An installed program: its path or name, and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program(Vec<String>);

/// The program with this entry, for example `com.vysp3r.ProtonPlus`. None if it is not installed.
pub fn find(id: &str) -> Option<Program> {
    let file = format!("applications/{id}.desktop");
    // The first one counts, as in the menu. One that is hidden there was removed by the player.
    let entry = folders()
        .into_iter()
        .find_map(|folder| fs::read_to_string(folder.join(&file)).ok())?;
    let hidden = value(&entry, "Hidden").is_some_and(|hidden| hidden == "true");
    let program = Program(arguments(value(&entry, "Exec")?)?);
    (!hidden && is_there(program.0.first()?)).then_some(program)
}

impl Program {
    /// It goes on when the launcher ends.
    pub fn start(&self) -> Result<()> {
        let (program, arguments) = self.0.split_first().context("The entry has no command")?;
        let mut child = Command::new(program)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .with_context(|| format!("{program} cannot be started"))?;
        // Somebody has to take note of its end, or it stays in the list of processes.
        thread::Builder::new().spawn(move || child.wait())?;
        Ok(())
    }
}

/// Where entries are, those of the player first. Flatpak's folders are only in the variable if the session was set up for it.
fn folders() -> Vec<PathBuf> {
    let shared = env::var_os("XDG_DATA_DIRS").filter(|dirs| !dirs.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut folders = vec![settings::data_home()];
    folders.extend(env::split_paths(&shared));
    folders.push(settings::data_home().join("flatpak/exports/share"));
    folders.push("/var/lib/flatpak/exports/share".into());
    folders.retain(|folder| folder.is_absolute());
    folders
}

/// A value from the first part of the entry. The other parts are more actions in the menu.
fn value<'a>(entry: &'a str, key: &str) -> Option<&'a str> {
    let lines = entry
        .lines()
        .skip_while(|line| line.trim() != "[Desktop Entry]");
    let mut lines = lines.skip(1).take_while(|line| !line.starts_with('['));
    lines.find_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim() == key).then(|| value.trim())
    })
}

/// Splits `Exec` as the Desktop Entry Specification says. Nothing is opened with the program, so the codes for files are left out.
fn arguments(line: &str) -> Option<Vec<String>> {
    // All texts in an entry have their backslashes twice. What is left of them protects letters in quotes.
    let line = line.replace(r"\\", r"\");
    let mut arguments = Vec::new();
    let mut current: Option<String> = None;
    let mut quoted = false;
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => {
                quoted = !quoted;
                current.get_or_insert_default();
            }
            '\\' => current.get_or_insert_default().push(letters.next()?),
            '%' => {
                if letters.next()? == '%' {
                    current.get_or_insert_default().push('%');
                }
            }
            ' ' if !quoted => arguments.extend(current.take()),
            _ => current.get_or_insert_default().push(letter),
        }
    }
    arguments.extend(current);
    (!quoted && !arguments.is_empty()).then_some(arguments)
}

fn is_there(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    is_installed(program)
}

/// Whether there is such a program in PATH.
pub fn is_installed(program: &str) -> bool {
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path).any(|dir| dir.is_absolute() && dir.join(program).is_file())
}
