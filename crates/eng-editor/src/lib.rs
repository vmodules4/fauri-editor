//! The editor, built on the engine alone: opens a game project ([`project`]: a folder with a `project.ron`), shows
//! its scenes and prefabs as the engine draws them, and shows a file again as soon as it changes
//! on disk. It knows no game: a game that wants its own components and materials applied makes
//! a small package that calls [`run`] with them (named in its `project.ron`); without one the
//! engine's `eng-editor` binary opens the project and the game's components are listed as the
//! files spell them (`eng_scene::UnknownComponents`). The hub (`eng-hub`) lists the projects
//! and starts the right one.
//!
//! The window, Unity-like (`ui`):
//!
//! * the toolbar on top: the open file, its viewpoints (1-9), the switches, the renderer and the
//!   status;
//! * on the left the Hierarchy (the open file's entities by name; a click selects, the marks
//!   fold) over the Project panel (the `.bsn` files of the project's folders, by folder; a click
//!   opens one - a scene or a prefab as it is, a material on a sphere; a shader is shown as
//!   text in the Inspector);
//! * on the right the Inspector: the selected entity's Transform and components with their
//!   fields, read by reflection, and those the editor does not know as the file spells them;
//! * the viewport between: a click selects what is under the cursor, outlined (`select`); the
//!   right mouse button held turns the camera, WASD moves it (`fly`), F frames the selection or
//!   the file.
//!
//! With a session (the hub's) the editor is one of the project's windows (`session`): the
//! selection is shared with Blender, the camera follows Blender's view (V), Enter shows the
//! selected entity's object in Blender.
//!
//! F5 builds the editor again (the game's code changed) and starts it again on the same file
//! (`rebuild`). The renderer (F9) starts the editor again with the other one on the same file and camera
//! ([`EditorArgs`]); the native renderer does not draw the panels, the keys still work there.

mod args;
pub mod files;
mod fly;
mod keys;
mod material;
mod open;
mod quest;
mod rebuild;
mod remote;
mod restart;
mod run;
mod select;
mod session;
mod source;
mod ui;

use bevy::prelude::*;

pub use args::EditorArgs;
// The interface games see (`eng-editor-api`), under this crate's name too.
pub use eng_editor_api::{EditorToggleApp, EditorToggles, Project, Selected, Toggle, Viewpoint, project};
pub use run::run;

/// The editor's plugins, added by [`run`] after the engine's.
pub(crate) struct EditorPlugin {
    pub project: Project,
    /// The project folder.
    pub dir: std::path::PathBuf,
    pub asset_dir: std::path::PathBuf,
    pub args: EditorArgs,
    pub native: bool,
    /// An unattended run (`--background`): it keeps to itself.
    pub background: bool,
}

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Act>()
            .init_resource::<EditorToggles>()
            .add_editor_toggle(open::STUDIO_LIGHT, KeyCode::KeyL, true)
            .insert_resource(open::Opened::new(self.args.open.clone()))
            .insert_resource(Native(self.native))
            .insert_resource(StartArgs(self.args.clone()));
        files::plugin(app, self.asset_dir.clone(), self.project.folders.clone());
        ui::plugin(app, &self.project.name);
        keys::plugin(app);
        fly::plugin(app);
        open::plugin(app);
        material::plugin(app);
        select::plugin(app);
        quest::plugin(app);
        source::plugin(app, self.args.source.clone());
        restart::plugin(app);
        rebuild::plugin(app, &self.project, &self.dir, self.args.rebuild);
        remote::plugin(app, self.dir.clone(), self.asset_dir.clone(), self.args.registry);
        if (!self.background || self.args.session) && !self.args.registry {
            session::plugin(app, self.dir.clone());
        }
    }
}

/// What a click in a panel or a key asks for.
#[derive(Message, Debug, Clone, PartialEq)]
pub(crate) enum Act {
    Fold(String),
    Open(String),
    Step(bool),
    View(usize),
    Frame,
    Toggle(usize),
    Renderer,
    /// Build the editor again, then start it again.
    Rebuild,
    /// Start again as it is (the same renderer).
    Restart,
    Panels,
    Select(Option<Entity>),
    /// Show the selected entity's object in Blender.
    Edit,
    Expand(Entity),
}

/// The native renderer draws.
#[derive(Resource)]
pub(crate) struct Native(pub bool);

/// The command line the editor was started with.
#[derive(Resource)]
pub(crate) struct StartArgs(pub EditorArgs);
