//! What the editor says to the session's other windows: the file it shows, its selection, its
//! camera, and the wish to see an entity's object in Blender.

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use eng_session::Request;
use serde_json::json;

use super::{LINK, Link, Own};
use crate::dock::{Dock, Wanted};
use crate::{Act, EditorToggles, Selected, open::Opened};

/// Seconds between two sayings of a moving camera.
const CAMERA_EVERY: f32 = 0.04;
/// Seconds between two sayings of the open file.
const SHOWS_EVERY: f32 = 2.0;
/// Seconds Blender's place for the window holds without being said again (it is said every
/// second; a Blender busy exporting is silent for a few).
const DOCK_HOLDS: f32 = 10.0;

/// What is open here (and the camera's angle), so a Blender with that file gives the window a place - and no place is
/// kept that nobody stands for any more (another file, no session, a silent Blender).
pub(super) fn shows(time: Res<Time<Real>>, mut link: ResMut<Link>, opened: Res<Opened>, mut dock: ResMut<Dock>, cameras: Query<&Projection, With<Camera3d>>) {
    let now = time.elapsed_secs();
    let linked = link.out.lock().is_ok_and(|out| out.is_some());
    let fresh = linked && !link.linked;
    link.linked = linked;
    let changed = link.shown != opened.path;
    if dock.wanted != Wanted::Own && (!linked || changed || now - link.at.dock > DOCK_HOLDS) {
        dock.wanted = Wanted::Own;
    }
    if linked && (fresh || changed || now - link.at.shows > SHOWS_EVERY) {
        link.shown = opened.path.clone();
        link.at.shows = now;
        // The camera's vertical angle: Blender's view takes the same, to show the same.
        let fov = cameras.iter().find_map(|projection| match projection {
            Projection::Perspective(perspective) => Some(perspective.fov),
            _ => None,
        });
        link.send(&Request::Say { topic: "shows".into(), data: json!({ "file": opened.path, "fresh": fresh, "fov": fov }) });
    }
}

/// The selection made here is said to the session's other windows.
pub(super) fn tell(mut link: ResMut<Link>, selected: Res<Selected>, own: Own) {
    if !selected.is_changed() {
        return;
    }
    if link.told.take() == Some(selected.0) {
        return;
    }
    let Some(file) = own.opened.path.clone() else { return };
    let id = selected.0.and_then(|entity| own.id(own.instance(entity).unwrap_or(entity), own.opened.root));
    link.send(&Request::Say { topic: "select".into(), data: json!({ "file": file, "ids": id.into_iter().collect::<Vec<_>>() }) });
}

/// The camera a person moved here (flown, a viewpoint, F) is said to Blender, whose view
/// follows. A move nobody made - a file opened and framed - is not said: Blender's view is
/// then the one to follow. A person moves with a key or the mouse.
#[allow(clippy::too_many_arguments)]
pub(super) fn look(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    toggles: Res<EditorToggles>,
    opened: Res<Opened>,
    cameras: Query<&Transform, With<Camera3d>>,
    mut link: ResMut<Link>,
) {
    let Some(now) = cameras.iter().next().copied() else { return };
    let Some(known) = link.pose.filter(|_| toggles.is_on(LINK)) else {
        (link.pose, link.moved) = (Some(now), false);
        return;
    };
    if known.translation.distance(now.translation) < 1e-4 && known.rotation.angle_between(now.rotation) < 1e-4 {
        return;
    }
    let acting = keys.get_pressed().len() + keys.get_just_released().len() + buttons.get_pressed().len() + buttons.get_just_released().len() > 0 || scroll.delta != Vec2::ZERO;
    if !acting && !link.moved {
        link.pose = Some(now);
        return;
    }
    link.moved = true;
    let Some(file) = opened.path.clone().filter(|_| time.elapsed_secs() - link.at.camera >= CAMERA_EVERY) else { return };
    (link.pose, link.moved, link.at.camera) = (Some(now), false, time.elapsed_secs());
    link.send(&Request::Say { topic: "camera".into(), data: json!({ "file": file, "position": now.translation.to_array(), "rotation": now.rotation.to_array() }) });
}

/// Alt+F7: Blender goes to its next layout of the view (alone, beside the view, the view alone).
pub(super) fn layout(mut acts: MessageReader<Act>, link: Res<Link>, opened: Res<Opened>) {
    if acts.read().any(|act| *act == Act::Layout)
        && let Some(file) = opened.path.clone()
    {
        link.send(&Request::Say { topic: "layout".into(), data: json!({ "file": file, "to": "next" }) });
    }
}

/// Enter: the selected entity's object in Blender, in the file it is made in.
pub(super) fn edit(mut acts: MessageReader<Act>, link: Res<Link>, selected: Res<Selected>, own: Own) {
    if !acts.read().any(|act| *act == Act::Edit) {
        return;
    }
    let Some(open) = own.opened.path.clone() else { return };
    let (file, id) = match selected.0 {
        None => (open, None),
        Some(entity) => match own.instance(entity) {
            // Inside an instance: the prefab's file and the object there.
            Some(instance) => (own.instances.get(instance).map(|isa| isa.source.to_string_lossy().replace('\\', "/")).unwrap_or(open), own.id(entity, Some(instance))),
            None => (open, own.id(entity, own.opened.root)),
        },
    };
    if link.send(&Request::Edit { file: file.clone(), ids: id.into_iter().collect() }) {
        info!("Blender: {file}");
    } else {
        warn!("Blender: no session to ask (open the project from the hub)");
    }
}
