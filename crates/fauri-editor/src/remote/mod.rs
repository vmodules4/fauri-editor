//! The Bevy Remote Protocol on `127.0.0.1:15702`: Blender's Skein addon asks the open editor for
//! the type registry (`registry.schema`) to list the components an artist can put on an object.
//! Only the editor serves it; a game's build has no `bevy_remote`.
//!
//! Besides the registered types, the registry lists one type per material shader of the project
//! (`shaders`): put on a Blender material, it becomes a `fauri_material::ShaderMaterial` file.
//! `skein/presets` gives each of them the values of the project's material files.
//!
//! The same registry is kept as a file in the project (`registry`): the add-on and the
//! converter read that, with or without an editor open.

mod presets;
pub(crate) mod registry;
mod shaders;

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::remote::builtin_methods::BRP_REGISTRY_SCHEMA_METHOD;
use bevy::remote::{BrpResult, RemotePlugin, http::{DEFAULT_PORT, RemoteHttpPlugin}};
use serde_json::{Value, json};

/// Skein asks for its presets (named component values) right after the registry.
const SKEIN_PRESETS: &str = "skein/presets";

/// The project's folder (the registry file is written there) and its assets folder, where the
/// shaders and material files are read on each request.
#[derive(Resource)]
pub(crate) struct Project {
    pub dir: PathBuf,
    pub assets: PathBuf,
    /// This program knows the project's types, so it writes the file; one that does not
    /// (the engine's editor on a game with a `types` package) serves the file as it is.
    pub writes: bool,
    /// The package that writes the file, for the one told to and unable.
    pub types: Option<String>,
}

/// `only_registry`: write the registry file and leave (`--registry`).
pub(crate) fn plugin(app: &mut App, project: Project, only_registry: bool) {
    // What the registry's export reads (RemotePlugin adds the same, when the port is free).
    app.insert_resource(project).init_resource::<bevy::remote::schemas::SchemaTypesMetadata>();
    if only_registry {
        app.add_systems(Startup, |world: &mut World| {
            let project = world.resource::<Project>();
            let done = if project.writes {
                AppExit::Success
            } else {
                error!("{}: this editor does not know the game's types; `{} --registry` writes them", registry::FILE, project.types.as_deref().unwrap_or_default());
                AppExit::error()
            };
            registry::save(world);
            world.write_message(done);
        });
        return;
    }
    app.add_systems(Startup, |world: &mut World| registry::save(world));
    // The server's task drops a failed bind silently: say here that a second editor has none.
    if std::net::TcpListener::bind(("127.0.0.1", DEFAULT_PORT)).is_err() {
        warn!("port {DEFAULT_PORT} is taken (another editor?): Blender reads the types from that one");
        return;
    }
    let remote = RemotePlugin::default().with_method_main(BRP_REGISTRY_SCHEMA_METHOD, schema).with_method_main(SKEIN_PRESETS, skein_presets);
    app.add_plugins((remote, RemoteHttpPlugin::default()));
    info!("Blender (Skein) reads the types at http://127.0.0.1:{DEFAULT_PORT}");
}

/// The registry Skein's Fetch asks for; the project's file is brought up to date with it (a
/// new shader shows without starting the editor again).
fn schema(In(_): In<Option<Value>>, world: &World) -> BrpResult {
    registry::save(world);
    registry::schema(world)
}

fn skein_presets(In(_): In<Option<Value>>, world: &World) -> BrpResult {
    match world.get_resource::<Project>() {
        Some(project) => Ok(presets::of_materials(&project.assets, &shaders::scan(&project.assets))),
        None => Ok(json!({})),
    }
}
