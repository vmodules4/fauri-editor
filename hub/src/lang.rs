//! The language of the hub and the editor (`fauri_editor_ui::words`): the system's, or one
//! picked by its button on the projects' page, kept in the hub's folder (`language.txt`). The
//! editor started from the hub reads the same file.

use fauri_editor_ui::words::{self, LANGS, Lang};
use fauri_editor_ui::{Loc, Wording};

/// The picked language, `None`: the system's.
fn picked() -> Option<Lang> {
    let file = crate::projects::lang_file()?;
    std::fs::read_to_string(file).ok().and_then(|id| Lang::parse(id.trim()).ok())
}

/// The button's words: the language now and where it comes from.
pub fn label() -> Wording {
    let (lang, id) = (words::lang(), format!("lang-{}", words::lang()));
    // A language with no name in the tables (a pseudo-language) shows its id.
    let name = Some(words::tr(&id)).filter(|name| !name.contains(&id)).unwrap_or_else(|| lang.to_string());
    let id = if picked().is_some() { "lang-button" } else { "lang-button-system" };
    Loc::new(id).with("name", name).into()
}

/// The next choice: the system's, then each language in turn.
pub fn next() {
    let langs: Vec<Lang> = LANGS.iter().filter_map(|id| Lang::parse(id).ok()).collect();
    let next = match picked() {
        None => langs.first().cloned(),
        Some(now) => langs.iter().position(|lang| *lang == now).and_then(|at| langs.get(at + 1)).cloned(),
    };
    let Some(file) = crate::projects::lang_file() else { return };
    words::remember(&file, next.as_ref());
    words::start(None, Some(&file));
}
