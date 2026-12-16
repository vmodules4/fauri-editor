//! The Inspector panel: the selected entity as `inspect` reads it, every frame - or the shader
//! file picked in the Project panel, as text (`source`); the panel is
//! built again only when something it shows changed. Components the editor does not know are
//! marked: they come from the file and are not applied.

use bevy::prelude::*;

use fauri_editor_ui::theme::{SIDE, size};
use fauri_editor_ui::{Add, Label, Tone};

use super::inspect::{Inspected, inspect};
use super::Slot;
use crate::{Selected, source::Source};

#[derive(Resource, Default)]
struct Shown(Option<Inspected>);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Shown>().add_systems(Update, (read, build).chain());
}

fn read(world: &mut World) {
    let source = world.resource::<Source>();
    let inspected = match &source.path {
        Some(path) => Some(Inspected { title: path.clone(), sections: Vec::new(), code: source.lines.clone() }),
        None => world.resource::<Selected>().0.and_then(|entity| inspect(world, entity)),
    };
    let mut shown = world.resource_mut::<Shown>();
    if shown.0 != inspected {
        shown.0 = inspected;
    }
}

fn build(mut commands: Commands, shown: Res<Shown>, slots: Query<(Entity, &Slot)>) {
    if !shown.is_changed() {
        return;
    }
    let Some((slot, _)) = slots.iter().find(|(_, slot)| **slot == Slot::Inspector) else { return };
    commands.entity(slot).despawn_related::<Children>().with_children(|panel| {
        let Some(inspected) = &shown.0 else {
            panel.add(Label::new("Nothing selected: click an object or a Hierarchy row").dim());
            return;
        };
        panel.add(Label::new(inspected.title.clone()).size(size::CARD).tone(Tone::Accent).margin(UiRect::bottom(Val::Px(6.0))));
        for section in &inspected.sections {
            let title = if section.unknown { format!("{}  (from the file, not applied)", section.title) } else { section.title.clone() };
            let header = Node { padding: UiRect::axes(Val::Px(4.0), Val::Px(2.0)), margin: UiRect::top(Val::Px(4.0)), ..default() };
            panel.spawn((header, BackgroundColor(SIDE))).with_children(|header| {
                header.add(Label::new(title).size(size::ROW).tone(if section.unknown { Tone::Dim } else { Tone::Plain }));
            });
            for (name, value) in &section.fields {
                panel.spawn(Node { padding: UiRect::left(Val::Px(8.0)), column_gap: Val::Px(6.0), ..default() }).with_children(|line| {
                    // A long name is cut at the column's edge, not drawn over the value.
                    line.spawn(Node { width: Val::Px(150.0), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }).with_children(|cell| {
                        cell.add(Label::new(name.clone()).dim().one_line());
                    });
                    line.spawn((Label::new(value.clone()).bundle(), Node { flex_grow: 1.0, flex_shrink: 1.0, min_width: Val::Px(0.0), ..default() }));
                });
            }
        }
        // Lines keep their length: the panel cuts what does not fit.
        for line in &inspected.code {
            panel.spawn((Label::new(line.clone()).size(size::FOOT).one_line().bundle(), Node { flex_shrink: 0.0, ..default() }));
        }
    });
}
