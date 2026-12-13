//! The Bevy Remote Protocol on `127.0.0.1:15702`: Blender's Skein addon asks the open editor for
//! the type registry (`registry.schema`) to list the components an artist can put on an object.
//! Only the editor serves it; a game's build has no `bevy_remote`.

use bevy::prelude::*;
use bevy::remote::{BrpResult, RemotePlugin, http::{DEFAULT_PORT, RemoteHttpPlugin}};
use serde_json::{Value, json};

/// Skein asks for its presets (named component values) right after the registry; none here, so
/// an empty answer rather than "no such method".
const SKEIN_PRESETS: &str = "skein/presets";

pub(crate) fn plugin(app: &mut App) {
    // The server's task drops a failed bind silently: say here that a second editor has none.
    if std::net::TcpListener::bind(("127.0.0.1", DEFAULT_PORT)).is_err() {
        warn!("port {DEFAULT_PORT} is taken (another editor?): Blender reads the types from that one");
        return;
    }
    app.add_plugins((RemotePlugin::default().with_method_main(SKEIN_PRESETS, no_presets), RemoteHttpPlugin::default()));
    info!("Blender (Skein) reads the types at http://127.0.0.1:{DEFAULT_PORT}");
}

fn no_presets(In(_): In<Option<Value>>) -> BrpResult {
    Ok(json!({}))
}
