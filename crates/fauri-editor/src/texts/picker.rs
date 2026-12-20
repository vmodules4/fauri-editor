//! The Inspector's key field: the key as a button that opens the picker, the lines under it,
//! and the picker - a search field, the keys that match (key, table, source text) and, when the
//! typed key is new, a button that adds it. Enter picks the first row (or adds the new key).

use bevy::prelude::*;
use fauri_editor_ui::theme::size;
use fauri_editor_ui::{Accepts, Add, Button, Field, Fields, Item, Label, Tone, Typed};

use super::view::{KeyView, PickerView};
use crate::{Act, Selected, Typing};

/// The search field's name.
pub(super) const SEARCH: &str = "key-search";

/// The entity whose picker is open.
#[derive(Resource, Default)]
pub(crate) struct KeyPicker {
    pub open: Option<Entity>,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<KeyPicker>().add_systems(Update, (open, enter.after(fauri_editor_ui::Heard), typing).chain());
}

/// The key field and, while open, the picker, into the Inspector's panel.
pub(crate) fn build(panel: &mut ChildSpawnerCommands, view: &KeyView) {
    let line = |panel: &mut ChildSpawnerCommands, name: String, add: &dyn Fn(&mut ChildSpawnerCommands)| {
        panel.spawn(Node { padding: UiRect::left(Val::Px(8.0)), column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }).with_children(|line| {
            line.spawn(Node { width: Val::Px(70.0), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }).with_children(|cell| {
                cell.add(Label::new(name).dim().one_line());
            });
            add(line);
        });
    };
    let open = view.picker.is_some();
    let shown = match (view.localized, view.key.is_empty()) {
        (false, _) => fauri_editor_ui::tr("editor-add-key"),
        (true, true) => fauri_editor_ui::tr("editor-no-key"),
        (true, false) => view.key.clone(),
    };
    line(panel, "key".into(), &|line| {
        line.add(Item::dense(shown.clone(), Act::KeyPicker(!open)).chosen(open).tone(if view.key.is_empty() { Tone::Dim } else { Tone::Accent }));
    });
    for (name, text, tone) in &view.lines {
        // A plain line named by a language is the game's text: in the game's font.
        let font = view.font.clone().filter(|_| !name.is_empty() && *tone == Tone::Plain);
        line(panel, name.clone(), &|line| {
            let mut words = line.spawn((Label::new(text.clone()).tone(*tone).bundle(), Node { flex_grow: 1.0, flex_shrink: 1.0, min_width: Val::Px(0.0), ..default() }));
            game_font(&mut words, font.clone(), size::LINE);
        });
    }
    if let Some(picker) = &view.picker {
        rows(panel, picker, view.font.clone());
    }
}

/// Game text in the game's font, when there is one.
fn game_font(words: &mut EntityCommands, font: Option<Handle<bevy::text::Font>>, px: f32) {
    if let Some(font) = font {
        words.insert(TextFont { font: font.into(), font_size: bevy::text::FontSize::Px(px), ..default() });
    }
}

fn rows(panel: &mut ChildSpawnerCommands, picker: &PickerView, font: Option<Handle<bevy::text::Font>>) {
    panel.spawn(Node { padding: UiRect::new(Val::Px(8.0), Val::Px(4.0), Val::Px(4.0), Val::Px(2.0)), ..default() }).with_children(|line| {
        line.add(Field::new(SEARCH, fauri_editor_ui::key("editor-key-search"), Accepts::Line).width(320.0));
    });
    if let Some((key, table, text)) = &picker.new_key {
        let words = if text.is_empty() { format!("Add {key} to {table}") } else { format!("Add {key} = {text} to {table}") };
        panel.spawn(Node { padding: UiRect::left(Val::Px(8.0)), ..default() }).with_children(|line| {
            line.add(Button::small(words, Act::NewKey).tone(Tone::Accent));
        });
    }
    for (key, table, text) in &picker.rows {
        panel.spawn(Node { padding: UiRect::left(Val::Px(8.0)), column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }).with_children(|line| {
            line.add(Item::dense(key.clone(), Act::PickKey(key.clone())));
            line.add(Label::new(table.clone()).size(size::FOOT).dim().one_line());
            let mut words = line.spawn((Label::new(text.clone()).size(size::FOOT).one_line().bundle(), Node { flex_shrink: 1.0, min_width: Val::Px(0.0), overflow: Overflow::clip(), ..default() }));
            game_font(&mut words, font.clone(), size::FOOT);
        });
    }
    let note = match (picker.rows.is_empty(), picker.more) {
        (true, _) => Some("no key matches".to_owned()),
        (false, 0) => None,
        (false, more) => Some(format!("{more} more: type more of the key or its text")),
    };
    if let Some(note) = note {
        panel.add(Label::new(note).dim().margin(UiRect::left(Val::Px(8.0))));
    }
    panel.spawn(Node { padding: UiRect::left(Val::Px(8.0)), ..default() }).with_children(|line| {
        line.add(Button::small(fauri_editor_ui::key("editor-close"), Act::KeyPicker(false)));
    });
}

/// The picker opens for the selected entity and closes when the selection changes.
fn open(mut acts: MessageReader<Act>, selected: Res<Selected>, mut picker: ResMut<KeyPicker>, mut fields: ResMut<Fields>) {
    for act in acts.read() {
        if let Act::KeyPicker(on) = act {
            picker.open = selected.0.filter(|_| *on);
            fields.clear(SEARCH);
        }
    }
    if picker.open.is_some() && picker.open != selected.0 {
        picker.open = None;
    }
}

/// Enter in the search: the new key, else the first key that matches.
fn enter(mut typed: MessageReader<Typed>, picker: Res<KeyPicker>, fields: Res<Fields>, texts: Option<Res<super::GameTexts>>, mut acts: MessageWriter<Act>) {
    if !typed.read().any(|typed| typed.field == SEARCH && typed.entered) || picker.open.is_none() {
        return;
    }
    let Some(texts) = texts else { return };
    let typed = fields.text(SEARCH);
    let (key, _) = super::view::new_key_of(typed);
    if super::view::is_new(&texts, typed) {
        acts.write(Act::NewKey);
    } else if let Some(first) = texts.index.search(if key.is_empty() { typed } else { &key }, 1).first() {
        acts.write(Act::PickKey(first.key.clone()));
    }
}

/// The editor's keys rest while the search field is there.
fn typing(picker: Res<KeyPicker>, mut typing: ResMut<Typing>) {
    let now = picker.open.is_some();
    if typing.0 != now {
        typing.0 = now;
    }
}
