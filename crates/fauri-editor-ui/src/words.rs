//! The tools' own words: the hub's and the editor's interface in the language the person
//! picked. Its tables are built into the programs (`assets/locales/` of this crate, Fluent) and kept
//! in a catalog of their own, apart from the texts of the game the editor shows (those are the
//! game's `Locale`): a key of the tools never resolves to a game's text, nor the other way.
//!
//! An element takes [`Wording`]: a key ([`key`], or a `Loc` with its values) or words given as
//! they are (a project's name, a path, a version, a line of a log). The pseudo-language
//! `qps-ploc` changes every keyed text, so words still given as they are stand out.
//!
//! The language: `--lang` (the hub) or `--ui-lang` (the editor), else the one remembered in
//! `remembered` (the hub's setting), else the system's best match, else English.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};

use bevy::prelude::*;
use fauri_locale::{Catalog, Priority};
pub use fauri_locale::{Lang, Loc};

/// The languages the tools are translated into, source first.
pub const LANGS: [&str; 2] = ["en", "ru"];

/// The tables, by language and name, as built into the program.
const TABLES: [(&str, &str, &str); 6] = [
    ("en", "kit", include_str!("../assets/locales/en/kit.ftl")),
    ("en", "hub", include_str!("../assets/locales/en/hub.ftl")),
    ("en", "editor", include_str!("../assets/locales/en/editor.ftl")),
    ("ru", "kit", include_str!("../assets/locales/ru/kit.ftl")),
    ("ru", "hub", include_str!("../assets/locales/ru/hub.ftl")),
    ("ru", "editor", include_str!("../assets/locales/ru/editor.ftl")),
];

const LAYER: &str = "tools";

static CATALOG: LazyLock<RwLock<Catalog>> = LazyLock::new(|| RwLock::new(catalog()));

fn lang_of(id: &str) -> Lang {
    Lang::parse(id).expect("a valid language id")
}

fn catalog() -> Catalog {
    let mut catalog = Catalog::new(lang_of(LANGS[0]));
    catalog.add_layer(LAYER, Priority::Engine);
    for (lang, name, source) in TABLES {
        for fault in catalog.add_table(LAYER, &lang_of(lang), name, source) {
            warn!("tools' texts, {lang}/{name}.ftl: {fault:?}");
        }
    }
    catalog
}

/// Words on an element: a key of the tools' tables, or words shown as they are.
#[derive(Clone, Debug)]
pub enum Wording {
    Key(Loc),
    Raw(String),
}

impl Wording {
    /// The words in the current language.
    pub fn text(&self) -> String {
        match self {
            Wording::Key(loc) => text(loc),
            Wording::Raw(text) => text.clone(),
        }
    }

    /// The key, for a script that presses a control by its key (`drive`).
    pub fn key(&self) -> Option<&str> {
        match self {
            Wording::Key(loc) => loc.key(),
            Wording::Raw(_) => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Wording::Raw(text) if text.is_empty())
    }
}

/// The text of that key of the tools' tables.
pub fn key(id: &str) -> Wording {
    Wording::Key(Loc::new(id))
}

/// The text of that key, now (a status line, a formatted line).
pub fn tr(id: &str) -> String {
    text(&Loc::new(id))
}

/// The text of a key with its values, now.
pub fn text(loc: &Loc) -> String {
    CATALOG.read().map(|catalog| catalog.text(loc)).unwrap_or_default()
}

impl From<Loc> for Wording {
    fn from(loc: Loc) -> Self {
        Wording::Key(loc)
    }
}

impl From<&str> for Wording {
    fn from(text: &str) -> Self {
        Wording::Raw(text.to_owned())
    }
}

impl From<String> for Wording {
    fn from(text: String) -> Self {
        Wording::Raw(text)
    }
}

impl From<&String> for Wording {
    fn from(text: &String) -> Self {
        Wording::Raw(text.clone())
    }
}

impl From<Cow<'_, str>> for Wording {
    fn from(text: Cow<'_, str>) -> Self {
        Wording::Raw(text.into_owned())
    }
}

/// The key a text of an element was made from: a script finds a control by it.
#[derive(Component, Clone, Debug)]
pub struct Keyed(pub String);

/// The language the tools speak now.
pub fn lang() -> Lang {
    CATALOG.read().map(|catalog| catalog.lang().clone()).unwrap_or_else(|_| lang_of(LANGS[0]))
}

/// Changes the language; a page built after it speaks it.
pub fn set_lang(lang: Lang) {
    if let Ok(mut catalog) = CATALOG.write() {
        catalog.set_lang(lang);
    }
}

/// The language at start: `forced` (any, pseudo-languages too), else the one remembered in
/// the file, else the system's best match, else the source.
pub fn start(forced: Option<&str>, remembered: Option<&Path>) -> Lang {
    let parse = |id: &str| Lang::parse(id.trim()).map_err(|error| warn!("language {id}: {error}")).ok();
    let known: Vec<Lang> = LANGS.iter().map(|id| lang_of(id)).collect();
    let saved = remembered.and_then(|file| std::fs::read_to_string(file).ok()).and_then(|id| parse(&id)).filter(|lang| known.contains(lang));
    let system: Vec<Lang> = sys_locale::get_locales().filter_map(|id| Lang::parse(&id).ok()).collect();
    let lang = forced.and_then(parse).or(saved).or_else(|| Lang::pick(&system, &known)).unwrap_or_else(|| known[0].clone());
    set_lang(lang.clone());
    lang
}

/// Keeps the choice in the file; `None`: the system's language again (the file goes).
pub fn remember(file: &Path, lang: Option<&Lang>) {
    let _ = std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")));
    let _ = match lang {
        Some(lang) => std::fs::write(file, lang.to_string()),
        None => std::fs::remove_file(file),
    };
}

/// The file the choice is kept in, in the hub's folder `hub`.
pub fn remembered_in(hub: &Path) -> PathBuf {
    hub.join("language.txt")
}

#[cfg(test)]
mod tests;
