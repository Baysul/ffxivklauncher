//! What can make the picture out of the scene as the game draws it: AMD's FSR, and ffxivk's own antialiasing techniques.
//!
//! ffxivk has one built in, and takes others from files `<name>.aa`, also while the game runs. Each begins with lines of text, as
//! `technique.rs` in ffxivk-upscale says. What the player reads about it is there, too: `name`, and a comment `# about:`.
use crate::renderer;
use std::{
    fs,
    io::{BufRead as _, BufReader, Read as _},
    path::Path,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upscaler {
    Fsr4,
    Fsr3,
    /// A technique with this name, which is that of its file. It does not have to be there.
    Own(String),
}

/// The technique that is built in. A file with this name takes its place.
const BUILT_IN: &str = "ffxivk";
/// Before the names of all others in the settings file.
const OTHER: &str = "aa:";

impl Upscaler {
    /// As ffxivk's `choices.rs` names them.
    pub fn name(&self) -> String {
        match self {
            Self::Fsr4 => "fsr4".into(),
            Self::Fsr3 => "fsr3".into(),
            Self::Own(name) if name == BUILT_IN => name.clone(),
            Self::Own(name) => format!("{OTHER}{name}"),
        }
    }

    /// Without any upscaling, so without FSR's presets.
    pub const fn is_own(&self) -> bool {
        matches!(self, Self::Own(_))
    }

    pub fn read(text: &str) -> Option<Self> {
        match text {
            "fsr4" => Some(Self::Fsr4),
            "fsr3" => Some(Self::Fsr3),
            BUILT_IN => Some(Self::Own(text.into())),
            _ => {
                let name = text.strip_prefix(OTHER).filter(|name| is_name(name));
                name.map(|name| Self::Own(name.into()))
            }
        }
    }
}

/// The same rules as in ffxivk's `techniques.rs`.
fn is_name(name: &str) -> bool {
    let is_part = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-');
    (1..=32).contains(&name.len()) && name.bytes().all(is_part)
}

/// One that the player can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    pub upscaler: Upscaler,
    pub name: String,
    /// How it works, and what to expect.
    pub text: String,
}

/// Those that are always there.
pub fn usual() -> Vec<Method> {
    [
        (
            Upscaler::Fsr4,
            "FSR 4",
            "AMD’s AI upscaling. The cleanest picture, but the slowest",
        ),
        (
            Upscaler::Fsr3,
            "FSR 3.1",
            "AMD’s upscaling without AI. Faster, but flickers and smears more",
        ),
        (
            Upscaler::Own(BUILT_IN.into()),
            "Temporal AA",
            "Blends several full-size frames. Close to FSR 4 and faster, but weaker in fast turns",
        ),
    ]
    .map(|(upscaler, name, text)| Method {
        upscaler,
        name: name.into(),
        text: text.into(),
    })
    .into()
}

/// All that there are now.
pub fn all() -> Vec<Method> {
    let mut all = usual();
    let folder = renderer::log_file().with_file_name("antialiasing");
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut others: Vec<_> = files
        .filter_map(|file| technique(&file.path()))
        .filter(|(_, other)| {
            let built_in = all.iter_mut().find(|one| one.upscaler == other.upscaler);
            built_in.is_none_or(|built_in| {
                built_in.clone_from(other);
                false
            })
        })
        .collect();
    others.sort_by(|(one, _), (other, _)| one.cmp(other));
    all.extend(others.into_iter().map(|(_, method)| method));
    all
}

/// What a file says about its technique, with the name of the file.
fn technique(path: &Path) -> Option<(String, Method)> {
    // The text is short, and the code of the shaders comes after it.
    const LONGEST: u64 = 64 << 10;
    let file = path.file_stem()?.to_str().filter(|name| is_name(name))?;
    if path.extension()? != "aa" {
        return None;
    }
    let lines = BufReader::new(fs::File::open(path).ok()?.take(LONGEST)).split(b'\n');
    let lines = lines.map_while(|line| String::from_utf8(line.ok()?).ok());
    let (mut name, mut about) = (None, None);
    for line in lines.take_while(|line| line.trim() != "data") {
        let value = |start| Some(line.trim().strip_prefix(start)?.trim().to_owned());
        name = name.or_else(|| value("name "));
        about = about.or_else(|| value("# about:"));
    }
    let method = Method {
        upscaler: Upscaler::Own(file.into()),
        name: name.filter(|name| !name.is_empty())?,
        text: about
            .filter(|about| !about.is_empty())
            .unwrap_or_else(|| format!("From the file {file}.aa, which doesn’t describe it")),
    };
    Some((file.into(), method))
}
