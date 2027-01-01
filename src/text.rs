//! The launcher's texts, in the player's language.
//!
//! They are in `i18n/<language>/ffxivk_launcher.ftl`, in the format of Project Fluent. A new folder there is a new language:
//! nothing here has to change for it. `t!` takes a text by its name, which the compiler looks up in the English file.
use gpui::SharedString;
use i18n_embed::{
    DesktopLanguageRequester, LanguageLoader as _,
    fluent::{FluentLanguageLoader, fluent_language_loader},
    unic_langid::LanguageIdentifier,
};
use std::sync::LazyLock;

/// The text with this name: `t!("work-part", item = 2, items = 4)`.
macro_rules! t {
    ($name:literal $(, $argument:ident = $value:expr)* $(,)?) => {
        gpui::SharedString::from(i18n_embed_fl::fl!(
            $crate::text::TEXTS,
            $name
            $(, $argument = $value)*
        ))
    };
}
pub(crate) use t;

#[derive(rust_embed::RustEmbed)]
#[folder = "i18n"]
struct Files;

pub static TEXTS: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let texts = fluent_language_loader!();
    load(&texts, &[]);
    texts
});

/// What the player can choose: `de` and its name in its own words, sorted by these names.
pub static LANGUAGES: LazyLock<Vec<(String, SharedString)>> = LazyLock::new(|| {
    let texts = fluent_language_loader!();
    let all = texts.available_languages(&Files).unwrap_or_default();
    let mut all: Vec<_> = all
        .into_iter()
        .map(|language| {
            load(&texts, std::slice::from_ref(&language));
            let name = i18n_embed_fl::fl!(texts, "language-name");
            (language.to_string(), name.into())
        })
        .collect();
    all.sort_by(|(_, one): &(_, SharedString), (_, other)| one.cmp(other));
    all
});

fn load(texts: &FluentLanguageLoader, wanted: &[LanguageIdentifier]) {
    // This adds English for what is missing. Without the files, which are part of the program, it would show the names.
    if let Err(error) = i18n_embed::select(texts, &Files, wanted) {
        eprintln!("The texts cannot be loaded: {error}");
    }
    // Invisible marks around inserted text, for languages that are written from right to left. Our fonts draw boxes.
    texts.set_use_isolating(false);
}

/// From now on, all texts are in this language. None: in that of the desktop, which can name several.
pub fn choose(language: Option<&str>) {
    let chosen = language.and_then(|language| language.parse().ok());
    let wanted = chosen.map_or_else(system, |language| vec![language]);
    load(&TEXTS, &wanted);
}

/// What the desktop asks for, from LANGUAGE, LC_ALL, LC_MESSAGES and LANG.
fn system() -> Vec<LanguageIdentifier> {
    DesktopLanguageRequester::requested_languages()
}

/// The language that the desktop's choice leads to, in its own words.
pub fn system_name() -> SharedString {
    let texts = fluent_language_loader!();
    load(&texts, &system());
    i18n_embed_fl::fl!(texts, "language-name").into()
}
