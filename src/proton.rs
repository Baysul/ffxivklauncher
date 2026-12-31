//! Installed Proton builds: what Steam finds, without the tools that are not Proton.
use crate::settings;
use std::{
    cmp::{Ordering, Reverse},
    collections::HashSet,
    env, fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proton {
    /// "Proton-CachyOS 11.0", "GE-Proton11-20"
    pub name: String,
    /// "Recommended. Tested with ffxivk", or that it was not, and whether it is from Steam.
    pub note: &'static str,
    pub dir: PathBuf,
}

/// A build and what tells it apart from others with the same name.
struct Build {
    proton: Proton,
    /// "20261204", from the version, if it has one.
    date: String,
    /// Made for Steam's runtime ("slr"), as the one that ffxivk was tested with.
    steam_runtime: bool,
}

/// The recommended build first, then the others by name.
pub fn installed() -> Vec<Proton> {
    let mut seen = HashSet::new();
    let mut builds = Vec::new();
    let mut add = |dir: PathBuf, steam: bool| {
        let real = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if is_proton(&dir) && seen.insert(real) {
            builds.push(build(dir, steam));
        }
    };
    let steam = steam_dirs();
    let extra = env::var_os("STEAM_EXTRA_COMPAT_TOOLS_PATHS").unwrap_or_default();
    let folders = steam.iter().map(|dir| dir.join("compatibilitytools.d"));
    for folder in folders
        .chain(env::split_paths(&extra))
        .chain(system_folders())
        .filter(|folder| folder.is_absolute())
    {
        for dir in tools(&folder) {
            add(dir, false);
        }
    }
    for library in steam_libraries() {
        for dir in entries(&library.join("steamapps/common")) {
            if file_name(&dir).starts_with("Proton") {
                add(dir, true);
            }
        }
    }

    // The newest one, if there are several.
    let recommended = (0..builds.len())
        .filter(|&i| builds[i].proton.name.starts_with("Proton-CachyOS"))
        .max_by(|&a, &b| {
            natural(&builds[a].proton.name, &builds[b].proton.name)
                .then_with(|| builds[a].date.cmp(&builds[b].date))
                .then_with(|| builds[a].steam_runtime.cmp(&builds[b].steam_runtime))
                // Of two equal ones, the first that was found.
                .then(b.cmp(&a))
        });
    if let Some(i) = recommended {
        builds[i].proton.note = "Recommended. Tested with ffxivk";
    }
    tell_apart(&mut builds, |build| build.date.clone());
    tell_apart(&mut builds, |build| file_name(&build.proton.dir));
    let mut builds: Vec<Proton> = builds.into_iter().map(|build| build.proton).collect();
    builds.sort_by(|a, b| {
        let first = |build: &Proton| Reverse(build.note.starts_with("Recommended"));
        first(a)
            .cmp(&first(b))
            .then_with(|| natural(&a.name, &b.name))
    });
    builds
}

/// Adds more to the names that several builds have.
fn tell_apart(builds: &mut [Build], more: impl Fn(&Build) -> String) {
    let names: Vec<String> = builds.iter().map(|b| b.proton.name.clone()).collect();
    for build in builds {
        let more = more(build);
        let same = names.iter().filter(|name| **name == build.proton.name);
        if same.count() > 1 && !more.is_empty() {
            build.proton.name += &format!(" ({more})");
        }
    }
}

fn build(dir: PathBuf, steam: bool) -> Build {
    let folder = file_name(&dir);
    // "<time> <version>", for example "1797453517 cachyos-11.0-20261204-slr".
    let version = fs::read_to_string(dir.join("version")).unwrap_or_default();
    let version = version.split_whitespace().last().unwrap_or_default();
    let date = version
        .split('-')
        .find(|part| part.len() == 8 && part.bytes().all(|byte| byte.is_ascii_digit()));
    let name = if steam {
        // "Proton - Experimental", "Proton 10.0"
        folder.replace(" - ", " ")
    } else if let Some(rest) = version.strip_prefix("cachyos-") {
        format!("Proton-CachyOS {}", first_part(rest))
    } else if let Some(rest) = version.strip_prefix("wineland-") {
        format!("Wineland {}", first_part(rest))
    } else if let Some(rest) = version.strip_prefix("dwproton-") {
        format!("DW-Proton {rest}")
    } else if version.starts_with("GE-Proton") {
        version.to_owned()
    } else {
        display_name(&dir).unwrap_or(folder)
    };
    Build {
        date: date.unwrap_or_default().to_owned(),
        steam_runtime: version.ends_with("-slr"),
        proton: Proton {
            name,
            note: if steam {
                "From Steam. Not tested with ffxivk"
            } else {
                "Not tested with ffxivk"
            },
            dir,
        },
    }
}

fn first_part(version: &str) -> &str {
    version.split('-').next().unwrap_or(version)
}

fn display_name(dir: &Path) -> Option<String> {
    let manifest = manifest(&dir.join("compatibilitytool.vdf"))?;
    let (_, tool) = compat_tools(&manifest).next()?;
    let name = tool.get("display_name")?.text()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Whether Steam would start it with its `proton` script, and the script and Wine are there.
/// This leaves out XLM-RB, which starts XIVLauncher, and the anti-cheat runtimes.
fn is_proton(dir: &Path) -> bool {
    let command = manifest(&dir.join("toolmanifest.vdf"))
        .and_then(|tree| Some(tree.get("manifest")?.get("commandline")?.text()?.to_owned()));
    let starts_proton = command.is_some_and(|command| {
        let program = command.split_whitespace().next().unwrap_or_default();
        program.trim_start_matches('/') == "proton"
    });
    let script = fs::metadata(dir.join("proton"));
    let wine = [
        "files/bin/wine",
        "files/bin/wine64",
        "dist/bin/wine",
        // Older builds unpack Wine when they first run.
        "proton_dist.tar",
    ];
    starts_proton
        && script.is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
        && wine.iter().any(|file| dir.join(file).is_file())
}

/// The tools in a `compatibilitytools.d`. Each is a folder, or a manifest that names a folder elsewhere.
/// The folder can also be a tool itself: `STEAM_EXTRA_COMPAT_TOOLS_PATHS` is used in both ways.
fn tools(folder: &Path) -> Vec<PathBuf> {
    let mut tools = vec![folder.to_path_buf()];
    for entry in entries(folder) {
        if entry.is_dir() {
            tools.push(entry);
        } else if entry
            .extension()
            .is_some_and(|extension| extension == "vdf")
            && let Some(manifest) = manifest(&entry)
        {
            let paths = compat_tools(&manifest).filter_map(|(_, tool)| tool.get("install_path"));
            // An absolute path replaces the folder.
            tools.extend(paths.filter_map(|path| Some(folder.join(path.text()?))));
        }
    }
    tools
}

/// The visible entries of a folder, sorted.
fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !file_name(path).starts_with('.'))
        .collect();
    entries.sort();
    entries
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn system_folders() -> impl Iterator<Item = PathBuf> {
    ["/usr/share", "/usr/local/share", "/opt"]
        .map(|dir| Path::new(dir).join("steam/compatibilitytools.d"))
        .into_iter()
}

/// Installations of Steam. `~/.steam/root` is normally a link to `~/.local/share/Steam`.
fn steam_dirs() -> Vec<PathBuf> {
    let home = settings::home();
    let mut seen = HashSet::new();
    [
        home.join(".steam/root"),
        home.join(".steam/steam"),
        settings::data_home().join("Steam"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
    ]
    .into_iter()
    .filter_map(|dir| fs::canonicalize(dir).ok())
    .filter(|dir| dir.is_dir() && seen.insert(dir.clone()))
    .collect()
}

/// Every folder that has a `steamapps`, also on other drives.
pub(crate) fn steam_libraries() -> Vec<PathBuf> {
    let mut libraries = Vec::new();
    for steam in steam_dirs() {
        let folders = manifest(&steam.join("steamapps/libraryfolders.vdf"));
        libraries.push(steam);
        let folders = folders.as_ref().and_then(|tree| tree.get("libraryfolders"));
        for (_, folder) in folders.into_iter().flat_map(vdf::Value::entries) {
            libraries.extend(
                folder
                    .get("path")
                    .and_then(vdf::Value::text)
                    .map(Into::into),
            );
        }
    }
    let mut seen = HashSet::new();
    libraries.retain(|dir| fs::canonicalize(dir).is_ok_and(|dir| seen.insert(dir)));
    libraries
}

fn manifest(path: &Path) -> Option<vdf::Value> {
    vdf::parse(&fs::read_to_string(path).ok()?)
}

fn compat_tools(manifest: &vdf::Value) -> impl Iterator<Item = &(String, vdf::Value)> {
    manifest
        .get("compatibilitytools")
        .and_then(|tree| tree.get("compat_tools"))
        .into_iter()
        .flat_map(vdf::Value::entries)
}

/// Compares numbers by their value, so that Proton 9 comes before Proton 10, and ignores case.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
        let (x, y) = (digits(a), digits(b));
        if x > 0 && y > 0 {
            let number = |text: &str| text.trim_start_matches('0').to_owned();
            let (left, right) = (number(&a[..x]), number(&b[..y]));
            let order = left.len().cmp(&right.len()).then(left.cmp(&right));
            if order.is_ne() {
                return order;
            }
            (a, b) = (&a[x..], &b[y..]);
            continue;
        }
        let (mut left, mut right) = (a.chars(), b.chars());
        let (Some(x), Some(y)) = (left.next(), right.next()) else {
            return a.len().cmp(&b.len());
        };
        let order = x.to_lowercase().cmp(y.to_lowercase());
        if order.is_ne() {
            return order;
        }
        (a, b) = (left.as_str(), right.as_str());
    }
}

/// Just enough of Valve's `KeyValues` text format for Steam's manifests.
mod vdf {
    #[derive(Debug)]
    pub enum Value {
        Text(String),
        Map(Vec<(String, Value)>),
    }

    impl Value {
        pub fn get(&self, key: &str) -> Option<&Value> {
            match self {
                Self::Map(entries) => entries
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(key))
                    .map(|(_, v)| v),
                Self::Text(_) => None,
            }
        }

        pub fn text(&self) -> Option<&str> {
            match self {
                Self::Text(t) => Some(t),
                Self::Map(_) => None,
            }
        }

        pub fn entries(&self) -> impl Iterator<Item = &(String, Value)> {
            match self {
                Self::Map(entries) => entries.iter(),
                Self::Text(_) => [].iter(),
            }
        }
    }

    enum Token {
        Text(String),
        Open,
        Close,
    }

    fn tokens(input: &str) -> Option<Vec<Token>> {
        let mut out = Vec::new();
        let mut chars = input.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                c if c.is_whitespace() => {}
                '{' => out.push(Token::Open),
                '}' => out.push(Token::Close),
                '/' if chars.peek() == Some(&'/') => {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                '"' => {
                    let mut text = String::new();
                    loop {
                        match chars.next()? {
                            '"' => break,
                            '\\' => match chars.next()? {
                                'n' => text.push('\n'),
                                't' => text.push('\t'),
                                other => text.push(other),
                            },
                            other => text.push(other),
                        }
                    }
                    out.push(Token::Text(text));
                }
                c => {
                    let mut text = String::from(c);
                    while let Some(&n) = chars.peek() {
                        if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                            break;
                        }
                        text.push(n);
                        chars.next();
                    }
                    out.push(Token::Text(text));
                }
            }
        }
        Some(out)
    }

    /// An open block: its key (none for the document) and the entries read so far.
    type Frame = (Option<String>, Vec<(String, Value)>);

    /// Parse a document into a map of its top-level keys. Returns `None` if malformed.
    pub fn parse(input: &str) -> Option<Value> {
        let tokens = tokens(input)?;
        let mut stack: Vec<Frame> = vec![(None, Vec::new())];
        let mut key: Option<String> = None;
        for token in tokens {
            match token {
                Token::Text(text) => match key.take() {
                    Some(k) => stack.last_mut()?.1.push((k, Value::Text(text))),
                    None => key = Some(text),
                },
                Token::Open => stack.push((Some(key.take()?), Vec::new())),
                Token::Close => {
                    let (name, entries) = stack.pop()?;
                    stack.last_mut()?.1.push((name?, Value::Map(entries)));
                }
            }
        }
        let (_, entries) = stack.pop()?;
        (stack.is_empty() && key.is_none()).then_some(Value::Map(entries))
    }
}
