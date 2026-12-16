//! The editor's program replaced under it: the hub updated itself (`fauri_session::update`)
//! and put a newer editor where this one was started from. The editor then starts again on the
//! same file and at the same camera, as it does after its own rebuild.

use std::time::SystemTime;

use bevy::prelude::*;

use crate::Act;
use crate::rebuild::{Plan, Rebuild};

/// How often the program's file is looked at, in seconds.
const EVERY: f32 = 2.0;

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Update, watch);
}

fn watch(time: Res<Time>, plan: Res<Plan>, rebuild: Res<Rebuild>, mut started: Local<Option<(u64, SystemTime)>>, mut next: Local<f32>, mut acts: MessageWriter<Act>) {
    if time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + EVERY;
    let Some(now) = std::fs::metadata(&plan.exe).ok().and_then(|meta| Some((meta.len(), meta.modified().ok()?))) else { return };
    // A rebuild replaces the program too, and starts the editor again itself.
    if started.is_none() || rebuild.busy() {
        *started = Some(now);
    } else if *started != Some(now) {
        *started = Some(now);
        info!("the editor's program was replaced by a newer one: starting again");
        acts.write(Act::Restart);
    }
}
