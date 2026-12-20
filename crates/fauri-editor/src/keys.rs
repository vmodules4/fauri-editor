//! The viewer's keys, as the panel's acts: PageDown / PageUp the next / previous file, F frame,
//! 1-9 a viewpoint, each switch's key, Tab the panels, F9 the renderer, F5 a rebuild, Enter the selection in Blender. And what the switch and
//! panels acts do. Alt+F7 asks Blender for its next layout of the view (as it does in Blender).

use bevy::prelude::*;

use crate::{Act, EditorToggles, Native, StartArgs, Typing, ui::PanelShown};

const VIEW_KEYS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Startup, start_switches).add_systems(PreUpdate, keys.after(bevy::input::InputSystems)).add_systems(Update, (switch, panel));
}

/// `--switch`: those switches on from the start.
fn start_switches(start: Res<StartArgs>, mut toggles: ResMut<EditorToggles>) {
    for label in &start.0.switches {
        if !toggles.0.iter().any(|toggle| &toggle.label == label) {
            warn!("--switch {label}: no such switch");
        }
        toggles.set(label, true);
    }
}

fn keys(input: Res<ButtonInput<KeyCode>>, toggles: Res<EditorToggles>, typing: Res<Typing>, mut acts: MessageWriter<Act>) {
    if typing.0 {
        return;
    }
    let fixed = [
        (KeyCode::PageDown, Act::Step(true)),
        (KeyCode::PageUp, Act::Step(false)),
        (KeyCode::KeyF, Act::Frame),
        (KeyCode::Tab, Act::Panels),
        (KeyCode::F9, Act::Renderer),
        (KeyCode::F5, Act::Rebuild),
        (KeyCode::Enter, Act::Edit),
    ];
    let views = VIEW_KEYS.into_iter().enumerate().map(|(index, key)| (key, Act::View(index)));
    let switches = toggles.0.iter().enumerate().map(|(index, toggle)| (toggle.key, Act::Toggle(index)));
    let alt = input.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if alt && input.just_pressed(KeyCode::F7) {
        acts.write(Act::Layout);
    }
    for (key, act) in fixed.into_iter().chain(views).chain(switches) {
        // With Alt a key is somebody else's (Blender's Alt+F... shortcuts).
        if input.just_pressed(key) && !alt {
            acts.write(act);
        }
    }
}

fn switch(mut acts: MessageReader<Act>, mut toggles: ResMut<EditorToggles>) {
    for act in acts.read() {
        if let Act::Toggle(index) = act
            && let Some(toggle) = toggles.0.get_mut(*index)
        {
            toggle.on = !toggle.on;
            info!("{} {}", toggle.label, if toggle.on { "on" } else { "off" });
        }
    }
}

/// Tab shows or hides the panels; with the native renderer there are none to show.
fn panel(mut acts: MessageReader<Act>, native: Res<Native>, mut shown: ResMut<PanelShown>) {
    let flips = acts.read().filter(|act| **act == Act::Panels).count();
    if flips % 2 == 1 && !native.0 {
        shown.0 = !shown.0;
    }
}
