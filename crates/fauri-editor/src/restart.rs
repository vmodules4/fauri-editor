//! Starting again, on the same file and at the same camera, while this one quits: with the other
//! renderer (F9: with or without `--native`), or as it is after a rebuild (`rebuild`). The native renderer is chosen when the window is
//! made, so it cannot change in a running app.

use bevy::prelude::*;

use crate::{Act, EditorArgs, EditorToggles, Native, StartArgs, fly, open::{Opened, STUDIO_LIGHT}, rebuild::Plan};

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Update, restart);
}

#[allow(clippy::too_many_arguments)]
fn restart(
    mut acts: MessageReader<Act>,
    native: Res<Native>,
    plan: Res<Plan>,
    start: Res<StartArgs>,
    opened: Res<Opened>,
    toggles: Res<EditorToggles>,
    cameras: Query<&Transform, With<Camera3d>>,
    mut exit: MessageWriter<AppExit>,
) {
    let asked: Vec<bool> = acts.read().filter_map(|act| match act {
        Act::Renderer => Some(!native.0),
        Act::Restart => Some(native.0),
        _ => None,
    }).collect();
    let Some(&native) = asked.last() else { return };
    let camera = cameras.iter().next().map(|transform| {
        let (yaw, pitch) = fly::angles(transform);
        (transform.translation, yaw, pitch)
    });
    // The studio light is set again by what the file has.
    let switches = toggles.0.iter().filter(|toggle| toggle.on && toggle.label != STUDIO_LIGHT).map(|toggle| toggle.label.clone()).collect();
    let now = EditorArgs { open: opened.path.clone(), camera: camera.or(start.0.camera), switches, ..default() };
    let args = now.restart_args(std::env::args().skip(1), native);
    let started = std::process::Command::new(&plan.exe).args(&args).spawn();
    match started {
        Ok(_) => {
            info!("starting again: {}", args.join(" "));
            exit.write(AppExit::Success);
        }
        Err(error) => error!("cannot start the editor again: {error}"),
    }
}
