//! Starting the editor on a project: the command line, the project file, the desktop shell
//! (window, camera, renderer) with the project's assets folder watched, then the game's
//! additions and the editor.

use std::path::PathBuf;

use bevy::prelude::*;
use fauri_input_desktop::DesktopInputPlugin;
use fauri_shell_desktop::{DesktopShell, ShellArgs};

use crate::{EditorArgs, EditorPlugin, Project};

/// The editor has one screen (the shell's `--perf` measures by screen).
#[derive(States, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct EditorScreen;

/// Runs the engine's editor - the one every project opens in, with no game's code - on the
/// project of `--project` (else the current folder).
pub fn run_engine() -> AppExit {
    start(false, |_| {})
}

/// Runs the editor with a game's code linked in (a game's own package, a programmer's tool):
/// `extend` adds the game's components, materials and switches before the editor's own
/// plugins. This one knows the game's types, so it writes them (`registry.json`).
pub fn run(extend: impl FnOnce(&mut App)) -> AppExit {
    start(true, extend)
}

fn start(with_game: bool, extend: impl FnOnce(&mut App)) -> AppExit {
    fauri_shell_desktop::mark_start();
    let (mut shell_args, rest) = ShellArgs::parse(std::env::args().skip(1));
    let args = match EditorArgs::parse(rest) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("{error}");
            return AppExit::error();
        }
    };
    let here = std::env::current_dir().unwrap_or_default();
    let dir: PathBuf = here.join(args.project.clone().unwrap_or_default());
    let project = match Project::load(&dir) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("{error}\nOpen a project from the hub (fauri-hub) or with --project <folder>.");
            return AppExit::error();
        }
    };
    let asset_dir = project.asset_dir(&dir);
    shell_args.watch_assets = true;
    shell_args.asset_dir = Some(asset_dir.to_string_lossy().into_owned());
    let (native, background) = (shell_args.native, shell_args.background);
    let shell = DesktopShell {
        title: format!("{} - Editor", project.name),
        size: (1600, 900),
        camera: Transform::from_xyz(3.0, 2.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
        fov_degrees: 60.0,
        dev_assets: "",
        no_vsync_env: "FAURI_EDITOR_NO_VSYNC",
    };
    shell.run::<EditorScreen>(shell_args, |_| {}, move |app| {
        extend(app);
        // What the game's additions did not bring already.
        if !app.is_plugin_added::<fauri_scene::ScenePlugin>() {
            app.add_plugins(fauri_scene::ScenePlugin);
        }
        if !app.is_plugin_added::<fauri_graphics_core::MipmapPlugin>() {
            app.add_plugins(fauri_graphics_core::MipmapPlugin);
        }
        if !app.is_plugin_added::<fauri_graphics_edges::EdgesPlugin>() {
            app.add_plugins(fauri_graphics_edges::EdgesPlugin);
        }
        // Materials that are a shader file and data, and the scene's light: no game code.
        if !app.is_plugin_added::<fauri_material::ShaderMaterialPlugin>() {
            app.add_plugins(fauri_material::ShaderMaterialPlugin);
        }
        if !app.is_plugin_added::<fauri_graphics_core::SceneLightPlugin>() {
            app.add_plugins(fauri_graphics_core::SceneLightPlugin { scene_depth: project.scene_depth });
        }
        // What the scene does to its finished picture (tone curve, bloom), shown in full.
        if !app.is_plugin_added::<fauri_graphics_post::PostPlugin>() {
            app.add_plugins(fauri_graphics_post::PostPlugin).insert_resource(fauri_graphics_post::PostQuality::High);
        }
        app.init_state::<EditorScreen>().add_plugins((DesktopInputPlugin, EditorPlugin { project, dir, asset_dir, args, native, background, with_game }));
    })
}
