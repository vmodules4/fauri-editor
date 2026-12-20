//! What the Inspector shows of a label's key, read from the world each frame: the key, the text
//! in the language shown or what is wrong with it, and the picker's rows while it is open.

use bevy::prelude::*;
use fauri_editor_ui::{Fields, Tone};
use fauri_loc::KeyState;
use fauri_locale_core::{Loc, Locale, Localized};
use fauri_ui_core::Label3d;

use super::GameTexts;
use super::picker::{KeyPicker, SEARCH};
use super::write::KeyNote;

/// Rows the picker shows at most.
const ROWS: usize = 40;

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct KeyView {
    /// The entity has a `Localized` (else: a label with its own text).
    pub localized: bool,
    pub key: String,
    /// Lines under the key: a name (a language) and a text, in a tone.
    pub lines: Vec<(String, String, Tone)>,
    pub picker: Option<PickerView>,
    /// The font game text is shown in.
    pub font: Option<Handle<bevy::text::Font>>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PickerView {
    /// Key, table, source text.
    pub rows: Vec<(String, String, String)>,
    /// Keys that match but are not shown.
    pub more: usize,
    /// The typed key is new: it, the table it would go to and its text.
    pub new_key: Option<(String, String, String)>,
}

/// The key view of a label (an entity with `Localized` or `Label3d`); none for other entities
/// or a game without texts.
pub(crate) fn key_view(world: &World, entity: Entity) -> Option<KeyView> {
    let texts = world.get_resource::<GameTexts>()?;
    let locale = world.get_resource::<Locale>()?;
    let entity_ref = world.get_entity(entity).ok()?;
    let localized = entity_ref.get::<Localized>();
    let label = entity_ref.get::<Label3d>();
    if localized.is_none() && label.is_none() {
        return None;
    }
    let key = localized.map(|localized| localized.key.clone()).unwrap_or_default();
    let lang = locale.switching_to().unwrap_or(locale.lang()).clone();
    let source = texts.index.source.clone().unwrap_or_else(|| locale.source().clone());
    let mut lines = Vec::new();
    match (localized, texts.index.state(&key, &lang)) {
        (None, _) => lines.push((String::new(), format!("own text {:?}: no language changes it", label.map(|label| label.text.as_str()).unwrap_or_default()), Tone::Warn)),
        (Some(_), KeyState::Empty) => lines.push((String::new(), "no key: the game's code sets the text".to_owned(), Tone::Dim)),
        (Some(_), KeyState::Unknown) => lines.push((lang.to_string(), format!("no key {key:?} in the tables of {source}"), Tone::Bad)),
        (Some(_), state) => {
            let text = locale.text(&Loc::new(key.clone()));
            lines.push((lang.to_string(), if text.is_empty() { "(empty)".to_owned() } else { text }, Tone::Plain));
            if state == KeyState::Missing {
                lines.push((String::new(), format!("not translated to {lang}: the {source} text shows"), Tone::Warn));
            }
        }
    }
    if let Some(error) = &texts.error {
        lines.push((String::new(), error.clone(), Tone::Bad));
    }
    if let Some((note, tone)) = world.get_resource::<KeyNote>().and_then(|note| note.0.clone().filter(|(_, _, at)| *at == entity).map(|(note, tone, _)| (note, tone))) {
        lines.push((String::new(), note, tone));
    }
    let picker = world.get_resource::<KeyPicker>().filter(|picker| picker.open == Some(entity)).map(|_| picker(texts, world.resource::<Fields>().text(SEARCH), label.filter(|_| localized.is_none())));
    let font = world.get_resource::<super::PreviewFont>().and_then(|font| font.0.clone());
    Some(KeyView { localized: localized.is_some(), key, lines, picker, font })
}

/// The rows for what is typed in the search, and the new key it would make.
fn picker(texts: &GameTexts, typed: &str, label: Option<&Label3d>) -> PickerView {
    let (key, text) = new_key_of(typed);
    let found = texts.index.search(if key.is_empty() { typed } else { &key }, usize::MAX);
    let rows = found.iter().take(ROWS).map(|entry| (entry.key.clone(), entry.table.clone(), entry.text.clone())).collect();
    let new_key = is_new(texts, typed).then(|| {
        // The label's own text, when nothing was typed after `=`: a raw label keeps its words.
        let text = text.or_else(|| label.map(|label| label.text.clone()).filter(|text| !text.is_empty())).unwrap_or_default();
        (key.clone(), texts.index.table_for(&key).unwrap_or_default(), text)
    });
    PickerView { rows, more: found.len().saturating_sub(ROWS), new_key }
}

/// What is typed makes a key to add: a key no table has, typed with its text (`key = Text`) or
/// matching nothing (a search that finds keys is no new key).
pub(super) fn is_new(texts: &GameTexts, typed: &str) -> bool {
    let (key, _) = new_key_of(typed);
    fauri_loc::keys::valid_key(&key) && texts.index.get(&key).is_none() && (typed.contains('=') || texts.index.search(&key, 1).is_empty())
}

/// `menu-play = Play` is a key and its text; `menu-play` a key alone.
pub(crate) fn new_key_of(typed: &str) -> (String, Option<String>) {
    match typed.split_once('=') {
        Some((key, text)) => (key.trim().to_owned(), Some(text.trim().to_owned()).filter(|text| !text.is_empty())),
        None => (typed.trim().to_owned(), None),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_typed_line_is_a_key_and_maybe_its_text() {
        assert_eq!(super::new_key_of(" menu-new = New game "), ("menu-new".to_owned(), Some("New game".to_owned())));
        assert_eq!(super::new_key_of("menu-new"), ("menu-new".to_owned(), None));
        assert_eq!(super::new_key_of("menu-new ="), ("menu-new".to_owned(), None));
    }
}
