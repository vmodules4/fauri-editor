//! The hub's window: a title row, the page's cards, the session's problems below them, the
//! page's buttons and the status line. The page shown is the projects (here) or one project's
//! (`page`).

use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

use crate::session::{Problems, Session};
use crate::{Does, Hub, Page};

pub const CARD: Color = Color::srgb(0.16, 0.16, 0.19);
const BUTTON: Color = Color::srgb(0.22, 0.36, 0.58);
pub const TEXT: Color = Color::srgb(0.88, 0.88, 0.9);
pub const DIM: Color = Color::srgb(0.56, 0.57, 0.62);

/// The nodes a page fills: the title row, the cards, the buttons.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Title,
    List,
    /// The project's actions and devices.
    Tools,
    Bar,
}

#[derive(Component)]
pub struct Status;

pub fn label(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color))
}

pub fn button(parent: &mut ChildSpawnerCommands, text: &str, does: Does) {
    let node = Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)), flex_shrink: 0.0, ..default() };
    parent.spawn((Button, node, BackgroundColor(BUTTON), does)).with_child(label(text, 14.0, TEXT));
}

/// A card: a title, a dim line under it, then its buttons.
pub fn card(list: &mut ChildSpawnerCommands, title: String, line: String, buttons: &[(&str, Does)]) {
    let node = Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)), column_gap: Val::Px(12.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() };
    list.spawn((node, BackgroundColor(CARD))).with_children(|card| {
        card.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: Val::Px(1.0), ..default() }).with_children(|text| {
            text.spawn(label(title, 15.0, TEXT));
            text.spawn(label(line, 12.0, DIM));
        });
        for (text, does) in buttons {
            button(card, text, *does);
        }
    });
}

pub fn spawn(mut commands: Commands) {
    commands.spawn(Camera2d);
    let column = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() };
    let row = Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() };
    let page = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), padding: UiRect::all(Val::Px(16.0)), ..column.clone() };
    commands.spawn(page).with_children(|page| {
        page.spawn((Part::Title, row.clone()));
        page.spawn((Part::List, RelativeCursorPosition::default(), ScrollPosition::default(), Node { flex_grow: 1.0, min_height: Val::Px(0.0), overflow: Overflow::scroll_y(), ..column.clone() }));
        page.spawn((Problems, RelativeCursorPosition::default(), ScrollPosition::default(), Node { flex_shrink: 0.0, max_height: Val::Percent(40.0), overflow: Overflow::scroll_y(), ..column.clone() }));
        page.spawn((Part::Tools, Node { flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(6.0), ..row.clone() }));
        page.spawn((Part::Bar, row));
        page.spawn((Status, label("", 13.0, DIM)));
    });
}

/// The wheel over a list scrolls it.
pub fn scroll(wheel: Res<AccumulatedMouseScroll>, mut lists: Query<(&RelativeCursorPosition, &mut ScrollPosition)>) {
    if wheel.delta.y == 0.0 {
        return;
    }
    let pixels = match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y * 44.0,
        MouseScrollUnit::Pixel => wheel.delta.y,
    };
    for (cursor, mut position) in &mut lists {
        if cursor.cursor_over() {
            position.0.y = (position.0.y - pixels).max(0.0);
        }
    }
}

pub fn build(mut commands: Commands, mut hub: ResMut<Hub>, session: Res<Session>, devices: Res<crate::devices::Devices>, parts: Query<(Entity, &Part)>, mut statuses: Query<&mut Text, With<Status>>) {
    for mut text in &mut statuses {
        if text.0 != hub.status {
            text.0.clone_from(&hub.status);
        }
    }
    if !hub.dirty {
        return;
    }
    hub.dirty = false;
    let project = match hub.page {
        Page::Project(index) => hub.entries.get(index).and_then(|entry| Some((entry.dir.clone(), entry.project.as_ref().ok()?.clone()))),
        Page::Projects => None,
    };
    for (entity, part) in &parts {
        let mut node = commands.entity(entity);
        node.despawn_related::<Children>();
        match (&project, part) {
            (Some((dir, project)), part) => {
                node.with_children(|node| crate::page::fill(node, *part, dir, project, &hub.name, &session, &devices));
            }
            (None, Part::Title) => {
                node.with_child(label("Projects", 22.0, TEXT));
            }
            (None, Part::Bar) => {
                node.with_children(|bar| {
                    button(bar, "Add project folder...", Does::Add);
                    button(bar, "Refresh", Does::Refresh);
                });
            }
            (None, Part::Tools) => {}
            (None, Part::List) => {
                node.with_children(|list| projects(list, &hub));
            }
        }
    }
}

fn projects(list: &mut ChildSpawnerCommands, hub: &Hub) {
    for (index, entry) in hub.entries.iter().enumerate() {
        let (name, editor) = match &entry.project {
            Ok(project) => (project.name.clone(), project.editor.as_ref().map_or("engine editor".to_owned(), |package| format!("own editor: {package}"))),
            Err(error) => ("(cannot read project.ron)".to_owned(), error.clone()),
        };
        let mut buttons = Vec::new();
        if entry.project.is_ok() {
            buttons.push(("Open", Does::Open(index)));
        }
        if hub.added.contains(&entry.dir) {
            buttons.push(("Remove", Does::Remove(index)));
        }
        card(list, name, format!("{}   |   {editor}", entry.dir.display()), &buttons);
    }
    if hub.entries.is_empty() {
        list.spawn(label("No projects: add a folder with a project.ron", 14.0, DIM));
    }
}
