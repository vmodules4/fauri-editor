//! The editor, built on the engine alone: opens a game project ([`project`]: a folder with a `project.ron`), shows
//! its scenes and prefabs as the engine draws them, and shows a file again as soon as it changes
//! on disk. It knows no game: the one `fauri-editor` binary opens every project, lists a game's
//! components as the files spell them (`fauri_scene::UnknownComponents`) and takes the places to
//! look from out of `project.ron`. The hub (`fauri-hub`) lists the projects and starts it.
//!
//! A game's code gets no editor of its own from the hub. What needs that code is a package of
//! the game that calls [`run`] with it - a programmer's tool: it writes the game's types
//! (`registry.json`, named by `types` in `project.ron`) and may preview what only the code
//! draws.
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
//! * a label's text key (`texts`): the key of a `Localized` with a picker that searches the
//!   game's tables, the text in the language shown, and the toolbar's choice of that language
//!   (the game's languages and the pseudo-languages), which nothing saves;
//! * the viewport between: a click selects what is under the cursor, outlined (`select`); the
//!   right mouse button held turns the camera, WASD moves it (`fly`), F frames the selection or
//!   the file.
//!
//! With a session (the hub's) the editor is one of the project's windows (`session`): the
//! selection and the camera are shared with Blender (V switches the camera's link), Enter
//! shows the selected entity's object in Blender, and on Windows the window sits inside
//! Blender's, in the area Blender keeps for it (`dock`).
//!
//! F5 builds the editor again (the game's code changed) and starts it again on the same file
//! (`rebuild`). The renderer (F9) starts the editor again with the other one on the same file and camera
//! ([`EditorArgs`]); the native renderer does not draw the panels, the keys still work there.

mod args;
mod dock;
pub mod files;
mod fly;
mod keys;
mod material;
mod open;
mod quest;
mod rebuild;
mod remote;
mod replaced;
mod restart;
mod run;
mod select;
mod session;
mod source;
mod texts;
mod ui;

use bevy::prelude::*;

pub use args::EditorArgs;
// The interface games see (`fauri-editor-api`), under this crate's name too.
pub use fauri_editor_api::{EditorToggleApp, EditorToggles, Project, Selected, Toggle, Viewpoint, project};
pub use run::{run, run_engine};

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
    /// A game's code is linked in (`run`): this program knows the game's types.
    pub with_game: bool,
}

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Act>()
            .init_resource::<EditorToggles>()
            .add_editor_toggle(open::STUDIO_LIGHT, KeyCode::KeyL, true)
            .insert_resource(open::Opened::new(self.args.open.clone()))
            .insert_resource(open::ViewRules(self.project.viewpoints.clone()))
            .insert_resource(Native(self.native))
            .init_resource::<Typing>()
            .insert_resource(StartArgs(self.args.clone()));
        files::plugin(app, self.asset_dir.clone(), self.project.folders.clone());
        session::jobs_plugin(app);
        ui::plugin(app, &self.project.name);
        keys::plugin(app);
        fly::plugin(app);
        open::plugin(app);
        material::plugin(app);
        select::plugin(app);
        quest::plugin(app);
        source::plugin(app, self.args.source.clone());
        restart::plugin(app);
        rebuild::plugin(app, self.project.types.as_ref().filter(|_| self.with_game), &self.dir, self.args.rebuild);
        replaced::plugin(app);
        let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(std::path::PathBuf::from);
        let remembered = base.map(|base| fauri_editor_ui::words::remembered_in(&fauri_session::tools::hub_folder(&base)));
        fauri_editor_ui::words::start(self.args.ui_lang.as_deref(), remembered.as_deref());
        texts::plugin(app, &self.dir, self.args.lang.as_deref());
        if let Some(script) = &self.args.drive {
            fauri_editor_ui::drive::plugin(app, script.clone());
        }
        remote::plugin(app, remote::Project { dir: self.dir.clone(), assets: self.asset_dir.clone(), writes: self.with_game || self.project.types.is_none(), types: self.project.types.clone() }, self.args.registry);
        let linked = (!self.background || self.args.session) && !self.args.registry;
        dock::plugin(app, self.args.dock && linked);
        if linked {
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
    /// Blender's next layout of the view.
    Layout,
    Expand(Entity),
    /// Show the scene's texts in this language (`texts`): not saved anywhere.
    Lang(String),
    /// Open (or close) the key picker of the selected label.
    KeyPicker(bool),
    /// The selected label gets this key.
    PickKey(String),
    /// The key typed in the picker is added to the source language's table, then picked.
    NewKey,
}

/// A field has the keyboard (the key picker's search): the editor's own keys rest.
#[derive(Resource, Default)]
pub(crate) struct Typing(pub bool);

/// The native renderer draws.
#[derive(Resource)]
pub(crate) struct Native(pub bool);

/// The command line the editor was started with.
#[derive(Resource)]
pub(crate) struct StartArgs(pub EditorArgs);
