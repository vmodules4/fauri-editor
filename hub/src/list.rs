//! The hub's page: the projects as cards with their buttons, the session's problems below
//! them, and the status line.

use bevy::prelude::*;

use crate::session::Problems;
use crate::{Does, Hub};

pub const CARD: Color = Color::srgb(0.16, 0.16, 0.19);
const BUTTON: Color = Color::srgb(0.22, 0.36, 0.58);
pub const TEXT: Color = Color::srgb(0.88, 0.88, 0.9);
pub const DIM: Color = Color::srgb(0.56, 0.57, 0.62);

#[derive(Component)]
pub struct List;

#[derive(Component)]
pub struct Status;

pub fn label(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color))
}

pub fn button(parent: &mut ChildSpawnerCommands, text: &str, does: Does) {
    let node = Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)), ..default() };
    parent.spawn((Button, node, BackgroundColor(BUTTON), does)).with_child(label(text, 14.0, TEXT));
}

pub fn spawn(mut commands: Commands) {
    commands.spawn(Camera2d);
    let column = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() };
    let page = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), padding: UiRect::all(Val::Px(16.0)), ..column.clone() };
    commands.spawn(page).with_children(|page| {
        page.spawn(label("Projects", 22.0, TEXT));
        page.spawn((List, Node { flex_grow: 1.0, min_height: Val::Px(0.0), overflow: Overflow::scroll_y(), ..column.clone() }));
        page.spawn((Problems, Node { flex_shrink: 0.0, max_height: Val::Percent(45.0), overflow: Overflow::scroll_y(), ..column.clone() }));
        page.spawn(Node { column_gap: Val::Px(8.0), ..default() }).with_children(|bar| {
            button(bar, "Add project folder...", Does::Add);
            button(bar, "Refresh", Does::Refresh);
        });
        page.spawn((Status, label("", 13.0, DIM)));
    });
}

pub fn build(mut commands: Commands, mut hub: ResMut<Hub>, lists: Query<Entity, With<List>>, mut statuses: Query<&mut Text, With<Status>>) {
    for mut text in &mut statuses {
        if text.0 != hub.status {
            text.0.clone_from(&hub.status);
        }
    }
    if !hub.dirty {
        return;
    }
    hub.dirty = false;
    let Ok(list) = lists.single() else { return };
    commands.entity(list).despawn_related::<Children>().with_children(|list| {
        for (index, entry) in hub.entries.iter().enumerate() {
            let card = Node { padding: UiRect::all(Val::Px(10.0)), column_gap: Val::Px(12.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() };
            list.spawn((card, BackgroundColor(CARD))).with_children(|card| {
                card.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: Val::Px(2.0), ..default() }).with_children(|text| {
                    let (name, editor) = match &entry.project {
                        Ok(project) => (project.name.clone(), project.editor.as_ref().map_or("engine editor".to_owned(), |package| format!("own editor: {package}"))),
                        Err(error) => ("(cannot read project.ron)".to_owned(), error.clone()),
                    };
                    text.spawn(label(name, 17.0, TEXT));
                    text.spawn(label(format!("{}   |   {editor}", entry.dir.display()), 12.0, DIM));
                });
                if entry.project.is_ok() {
                    button(card, "Open", Does::Open(index));
                }
                if hub.added.contains(&entry.dir) {
                    button(card, "Remove", Does::Remove(index));
                }
            });
        }
        if hub.entries.is_empty() {
            list.spawn(label("No projects: add a folder with a project.ron", 14.0, DIM));
        }
    });
}

