//! The toolbar: the open file's viewpoints (1-9), the switches (each with its key), the renderer
//! (F9 starts the editor again with the other one), the rebuild (F5) and the status: the build, what is open, how many times
//! it was reloaded, what failed to load, the camera's speed.

use bevy::prelude::*;

use fauri_editor_ui::{Progress, Tasks, Tone};

use super::{Row, Slot, fill};
use crate::session::Jobs;
use crate::{Act, EditorToggles, Native, Viewpoint, fly, open::Opened, rebuild::Rebuild};

/// The task of the toolbar's bar.
pub(super) const GOING: &str = "going";

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (build, status, going));
}

/// A key as the toolbar names it: `KeyL` as `L`, `Digit1` as `1`.
fn key_name(key: KeyCode) -> String {
    let name = format!("{key:?}");
    name.strip_prefix("Key").or_else(|| name.strip_prefix("Digit")).unwrap_or(&name).to_owned()
}

fn build(
    mut commands: Commands,
    toggles: Res<EditorToggles>,
    native: Res<Native>,
    points: Query<(&Viewpoint, &GlobalTransform)>,
    slots: Query<(Entity, &Slot)>,
    mut built: Local<[Option<Vec<Row>>; 2]>,
) {
    let views: Vec<Row> = fly::viewpoints(&points).into_iter().enumerate().map(|(index, (name, _))| Row::new(format!("{} {name}", index + 1), Act::View(index))).collect();
    let mut switches: Vec<Row> = toggles
        .0
        .iter()
        .enumerate()
        .map(|(index, toggle)| Row { tone: if toggle.on { Tone::Accent } else { Tone::Dim }, ..Row::new(format!("{} [{}]", toggle.label, key_name(toggle.key)), Act::Toggle(index)) })
        .collect();
    switches.push(Row::new(format!("{} [F9]", fauri_editor_ui::words::text(&fauri_editor_ui::Loc::new("editor-renderer").with("which", if native.0 { "native" } else { "bevy" }))), Act::Renderer));
    switches.push(Row::new(format!("{} [F5]", fauri_editor_ui::tr("editor-rebuild")), Act::Rebuild));
    switches.push(Row::new(format!("{} [Enter]", fauri_editor_ui::tr("editor-blender")), Act::Edit));
    switches.push(Row::new(format!("{} [Alt+F7]", fauri_editor_ui::tr("editor-layout")), Act::Layout));
    for (index, (slot, rows)) in [(Slot::Views, views), (Slot::Switches, switches)].into_iter().enumerate() {
        if built[index].as_ref() != Some(&rows) && fill(&mut commands, &slots, slot, &rows) {
            built[index] = Some(rows);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn status(opened: Res<Opened>, rebuild: Res<Rebuild>, jobs: Res<Jobs>, fly: Res<fly::Fly>, mut shown: Local<String>, mut lines: Query<(&Slot, &mut Text, &mut TextColor)>) {
    let what = match (&opened.path, &opened.error, opened.spawns) {
        (None, _, _) => fauri_editor_ui::tr("editor-nothing-open"),
        (Some(path), Some(error), _) => format!("{path}: NOT LOADED: {error}"),
        (Some(path), None, 0) => format!("{path}: loading..."),
        (Some(path), None, 1) => path.clone(),
        (Some(path), None, spawns) => format!("{path}: reloaded {} time(s)", spawns - 1),
    };
    let going = rebuild.status.clone().or_else(|| jobs.running().map(|job| job.title.clone()));
    let line = format!("{}{what}   |   speed {:.2} m/s", going.map(|going| format!("{going}   |   ")).unwrap_or_default(), fly.speed);
    if *shown == line {
        return;
    }
    shown.clone_from(&line);
    let tone = if opened.error.is_some() || rebuild.failed { Tone::Bad } else { Tone::Dim };
    for (_, mut text, mut color) in lines.iter_mut().filter(|(slot, ..)| **slot == Slot::Status) {
        (text.0, color.0) = (line.clone(), tone.color());
    }
}

/// The bar of the rebuild, else of the session's running job (an import, a build asked for in
/// the hub).
fn going(rebuild: Res<Rebuild>, jobs: Res<Jobs>, mut tasks: ResMut<Tasks>, mut slots: Query<(&Slot, &mut Node)>) {
    let now = rebuild.busy().then(|| rebuild.part).or_else(|| jobs.running().map(|job| job.part));
    match now {
        Some(part) => tasks.set(GOING, Progress::new("", part)),
        None => tasks.end(GOING),
    }
    let display = if now.is_some() { Display::Flex } else { Display::None };
    for (_, mut node) in slots.iter_mut().filter(|(slot, node)| **slot == Slot::Going && node.display != display) {
        node.display = display;
    }
}
