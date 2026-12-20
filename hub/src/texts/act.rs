//! What the Texts section's buttons and fields do.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fauri_editor_ui::{Fields, Pressed, Typed};

use super::{Act, Editing, Texts};
use crate::{Does, Hub};

/// The fields' names.
pub const SEARCH: &str = "texts-search";
pub const ENTRY: &str = "texts-entry";
/// How many letters a field takes (`fauri_editor_ui::Accepts::Line`).
pub const MOST: usize = 400;

/// A multi-line entry in the one-line field: `\n` stands for a line end.
pub fn one_line(entry: &str) -> String {
    entry.replace('\n', "\\n")
}

pub fn lines(field: &str) -> String {
    field.replace("\\n", "\n")
}

pub fn press(mut pressed: MessageReader<Pressed<Does>>, mut texts: ResMut<Texts>, mut hub: ResMut<Hub>, mut fields: ResMut<Fields>) {
    for Pressed(does) in pressed.read() {
        let Does::Texts(act) = *does else { continue };
        hub.dirty = true;
        match act {
            Act::Lang(at) => {
                texts.lang = texts.langs.get(at).map(|(lang, _)| lang.clone()).or(texts.lang.clone());
                texts.editing = None;
                texts.reload();
            }
            Act::OnlyOpen => texts.only_open = !texts.only_open,
            Act::Edit(at) => edit(&mut texts, &mut fields, at),
            Act::Save => save(&mut texts, &mut hub, &fields),
            Act::Cancel => texts.editing = None,
        }
    }
}

/// Enter in the entry saves it; a search typed shows its rows.
pub fn typed(mut typed: MessageReader<Typed>, mut texts: ResMut<Texts>, mut hub: ResMut<Hub>, fields: Res<Fields>) {
    for typed in typed.read() {
        match typed.field {
            SEARCH => hub.dirty = true,
            ENTRY if typed.entered && texts.editing.is_some() => {
                save(&mut texts, &mut hub, &fields);
                hub.dirty = true;
            }
            _ => {}
        }
    }
}

fn edit(texts: &mut Texts, fields: &mut Fields, at: usize) {
    let (Some(locales), Some(lang), Some(row)) = (&texts.locales, &texts.lang, texts.rows.get(at)) else { return };
    let source_lang = locales.manifest().map(|(_, manifest)| manifest.source).ok();
    let entry = |lang: &fauri_loc::Lang| fauri_loc::entry_text(locales, lang, &row.key).ok().flatten().map(|(_, text)| text);
    let now = entry(lang);
    let source = source_lang.as_ref().and_then(entry).unwrap_or_default();
    let start = now.clone().unwrap_or_else(|| source.clone());
    fields.clear(ENTRY);
    texts.prefill = Some((one_line(&start), 3));
    texts.editing = Some(Editing { key: row.key.clone(), source, now, errors: Vec::new() });
}

fn save(texts: &mut Texts, hub: &mut Hub, fields: &Fields) {
    let (Some(locales), Some(lang), Some(editing)) = (&texts.locales, &texts.lang, &texts.editing) else { return };
    match fauri_loc::save_entry(locales, lang, &editing.key, &lines(fields.text(ENTRY))) {
        Ok(file) => {
            hub.status = format!("{} ({lang}): {file} {}", editing.key, fauri_editor_ui::tr("texts-saved"));
            texts.editing = None;
            texts.reload();
        }
        Err(errors) => {
            if let Some(editing) = &mut texts.editing {
                editing.errors = errors;
            }
        }
    }
}

/// The entry typed into its field once the field is on the page: the field with the keyboard
/// takes the keys, and while editing it is the only field shown.
pub fn prefill(mut texts: ResMut<Texts>, windows: Query<Entity, With<PrimaryWindow>>, mut keys: MessageWriter<KeyboardInput>) {
    let Some((text, wait)) = &mut texts.prefill else { return };
    if *wait > 0 {
        *wait -= 1;
        return;
    }
    if let Some(window) = windows.iter().next() {
        keys.write(KeyboardInput { key_code: KeyCode::F24, logical_key: Key::Character(text.as_str().into()), state: ButtonState::Pressed, text: None, repeat: false, window });
    }
    texts.prefill = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_goes_through_the_one_line_field_unchanged() {
        let entry = "left = { $n ->\n    [one] { $n } module\n   *[other] { $n } modules\n}";
        assert_eq!(lines(&one_line(entry)), entry);
        assert!(!one_line(entry).contains('\n'));
    }
}
