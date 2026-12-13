//! The Bevy Remote Protocol on `127.0.0.1:15702`: Blender's Skein addon asks the open editor for
//! the type registry (`registry.schema`) to list the components an artist can put on an object.
//! Only the editor serves it; a game's build has no `bevy_remote`.
//!
//! Besides the registered types, the registry lists one type per material shader of the project
//! (`shaders`): put on a Blender material, it becomes an `eng_material::ShaderMaterial` file.
//! `skein/presets` gives each of them the values of the project's material files.

mod presets;
mod shaders;

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::remote::builtin_methods::{BRP_REGISTRY_SCHEMA_METHOD, export_registry_types};
use bevy::remote::{BrpResult, RemotePlugin, http::{DEFAULT_PORT, RemoteHttpPlugin}};
use serde_json::{Value, json};

/// Skein asks for its presets (named component values) right after the registry.
const SKEIN_PRESETS: &str = "skein/presets";

/// The project's assets folder, where the shaders and material files are read on each request.
#[derive(Resource)]
struct ProjectAssets(PathBuf);

pub(crate) fn plugin(app: &mut App, assets: PathBuf) {
    // The server's task drops a failed bind silently: say here that a second editor has none.
    if std::net::TcpListener::bind(("127.0.0.1", DEFAULT_PORT)).is_err() {
        warn!("port {DEFAULT_PORT} is taken (another editor?): Blender reads the types from that one");
        return;
    }
    let remote = RemotePlugin::default().with_method_main(BRP_REGISTRY_SCHEMA_METHOD, schema).with_method_main(SKEIN_PRESETS, skein_presets);
    app.insert_resource(ProjectAssets(assets)).add_plugins((remote, RemoteHttpPlugin::default()));
    info!("Blender (Skein) reads the types at http://127.0.0.1:{DEFAULT_PORT}");
}

/// Bevy's registry and the project's material shaders.
fn schema(In(params): In<Option<Value>>, world: &World) -> BrpResult {
    let mut all = export_registry_types(In(params), world)?;
    if let (Some(map), Some(assets)) = (all.as_object_mut(), world.get_resource::<ProjectAssets>()) {
        for shader in shaders::scan(&assets.0) {
            map.insert(shader.type_path.clone(), shader.schema());
        }
    }
    Ok(all)
}

fn skein_presets(In(_): In<Option<Value>>, world: &World) -> BrpResult {
    match world.get_resource::<ProjectAssets>() {
        Some(assets) => Ok(presets::of_materials(&assets.0, &shaders::scan(&assets.0))),
        None => Ok(json!({})),
    }
}
