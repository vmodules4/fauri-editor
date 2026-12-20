//! The Texts section's body, added to the page's body when `frame` built it without it.

use bevy::prelude::*;
use fauri_editor_ui::{Accepts, Add, Button, Card, Chip, Field, Fields, Heading, Label, Loc, Note, Switch, Tone, key};
use fauri_loc::RowState;

use super::act::{ENTRY, MOST, SEARCH, one_line};
use super::{Act, Texts};
use crate::{Does, Hub, Page, Section};
use crate::frame::Part;

/// At most so many rows on the page: a search finds the rest.
const ROWS: usize = 150;

/// What the section adds to the page's body; a page built again has none.
#[derive(Component)]
pub struct Added;

pub fn fill(mut commands: Commands, texts: Res<Texts>, hub: Res<Hub>, fields: Res<Fields>, parts: Query<(Entity, &Part)>, added: Query<(), With<Added>>) {
    if !matches!(hub.page, Page::Project(_)) || hub.section != Section::Texts || texts.dir.is_none() || !added.is_empty() {
        return;
    }
    let Some(body) = parts.iter().find(|(_, part)| **part == Part::Body).map(|(entity, _)| entity) else { return };
    let column = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() };
    commands.entity(body).with_children(|node| {
        node.spawn((Added, column)).with_children(|node| body_of(node, &texts, &fields));
    });
}

fn body_of(node: &mut ChildSpawnerCommands, texts: &Texts, fields: &Fields) {
    if texts.langs.is_empty() {
        node.add(Note::new(texts.error.clone().unwrap_or_else(|| fauri_editor_ui::tr("texts-none"))));
        node.add(Card::new("fauri loc init").line(key("texts-none")));
        return;
    }
    if let Some(stats) = &texts.stats {
        node.add(Heading::new(Loc::new("texts-stats").with("name", stats.name.to_string()).with("lang", stats.lang.to_string()).with("translated", stats.translated as f64).with("missing", stats.missing as f64).with("stale", stats.stale as f64).with("keys", stats.keys as f64)));
    }
    node.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), margin: UiRect::bottom(Val::Px(8.0)), ..default() }).with_children(|row| {
        for (at, (lang, name)) in texts.langs.iter().enumerate() {
            let text = format!("{name} ({lang})");
            match texts.lang.as_ref() == Some(lang) {
                true => row.add(Button::main(text, Does::Texts(Act::Lang(at)))),
                false => row.add(Button::quiet(text, Does::Texts(Act::Lang(at)))),
            };
        }
    });
    if let Some(error) = &texts.error {
        node.add(Label::new(error.clone()).tone(Tone::Bad));
    }
    match &texts.editing {
        Some(editing) => edit(node, editing),
        None => list(node, texts, fields),
    }
}

fn edit(node: &mut ChildSpawnerCommands, editing: &super::Editing) {
    node.add(Heading::new(&editing.key));
    node.add(Label::new(key("texts-source")).dim()).add(Label::new(editing.source.clone()));
    node.add(Label::new(key("texts-now")).dim()).add(Label::new(editing.now.clone().unwrap_or_else(|| fauri_editor_ui::tr("texts-not-yet"))));
    let start = editing.now.as_deref().unwrap_or(&editing.source);
    if one_line(start).chars().count() > MOST {
        node.add(Note::new(key("texts-too-long"))).add(Button::quiet(key("texts-cancel"), Does::Texts(Act::Cancel)));
        return;
    }
    node.add(Note::new(key("texts-edit-help")));
    node.add(Field::new(ENTRY, key("texts-edit-hint"), Accepts::Line).width(720.0));
    for error in &editing.errors {
        node.add(Label::new(error.clone()).tone(Tone::Bad));
    }
    node.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(8.0), margin: UiRect::top(Val::Px(8.0)), ..default() }).with_children(|row| {
        row.add(Button::main(key("texts-save"), Does::Texts(Act::Save))).add(Button::quiet(key("texts-cancel"), Does::Texts(Act::Cancel)));
    });
}

fn list(node: &mut ChildSpawnerCommands, texts: &Texts, fields: &Fields) {
    node.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(10.0), margin: UiRect::bottom(Val::Px(8.0)), ..default() }).with_children(|row| {
        row.add(Field::new(SEARCH, key("texts-search-hint"), Accepts::Line).width(360.0));
        row.add(Switch::new(texts.only_open, Does::Texts(Act::OnlyOpen))).add(Label::new(key("texts-only-open")));
    });
    let shown = fauri_loc::rows::filter(&texts.rows, fields.text(SEARCH), texts.only_open);
    if shown.is_empty() {
        node.add(Note::new(key("texts-nothing-found")));
    }
    for row in shown.iter().take(ROWS) {
        let at = texts.rows.iter().position(|known| known.key == row.key).unwrap_or_default();
        let (word, tone) = match row.state {
            RowState::Translated => ("texts-translated", Tone::Good),
            RowState::Missing => ("texts-missing", Tone::Bad),
            RowState::Stale => ("texts-stale", Tone::Warn),
            RowState::Same => ("texts-same", Tone::Dim),
        };
        let line = format!("[{}]  {}  ->  {}", row.table, row.source, row.text.as_deref().unwrap_or("-"));
        node.add(Card::new(row.key.clone()).line(line).end(Chip::new(key(word), tone)).end(Button::small(key("texts-edit"), Does::Texts(Act::Edit(at)))));
    }
    if shown.len() > ROWS {
        node.add(Note::new(Loc::new("texts-more").with("count", (shown.len() - ROWS) as f64)));
    }
}
