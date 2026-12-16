//! The editor's interface for games: what a game's code names to show itself in the editor,
//! without the editor's panels and window (`fauri-editor`, which only a game's editor package
//! links, to call its `run`).
//!
//! * [`project`]: the project file (`project.ron`) the hub and the editor open a game by;
//! * [`Viewpoint`]: a place to look from that a scene carries (the toolbar's 1-9);
//! * [`EditorToggles`], [`EditorToggleApp`]: the toolbar's switches, a game's own among them;
//! * [`Selected`]: the entity selected in the editor.

pub mod android;
pub mod desktop;
pub mod project;

use bevy::prelude::*;

pub use project::Project;

/// A place to look from that comes with the scene (a player's seat, a camera placement): the
/// entity's world pose times `eye`. A game's editor package puts it on the scene's entities.
#[derive(Component, Debug, Clone)]
pub struct Viewpoint {
    pub label: String,
    pub eye: Transform,
}

/// The selected entity of the open file.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Selected(pub Option<Entity>);

/// The editor's switches, in the toolbar's order.
#[derive(Resource, Debug, Default)]
pub struct EditorToggles(pub Vec<Toggle>);

/// A switch of the toolbar.
#[derive(Debug, Clone)]
pub struct Toggle {
    pub label: String,
    pub key: KeyCode,
    pub on: bool,
}

impl EditorToggles {
    /// Whether the switch with this label is on (`false` for no such switch).
    pub fn is_on(&self, label: &str) -> bool {
        self.0.iter().any(|toggle| toggle.label == label && toggle.on)
    }

    pub fn set(&mut self, label: &str, on: bool) {
        for toggle in self.0.iter_mut().filter(|toggle| toggle.label == label) {
            toggle.on = on;
        }
    }
}

pub trait EditorToggleApp {
    /// A switch in the toolbar, flipped by a click or by `key`.
    fn add_editor_toggle(&mut self, label: &str, key: KeyCode, on: bool) -> &mut Self;
}

impl EditorToggleApp for App {
    fn add_editor_toggle(&mut self, label: &str, key: KeyCode, on: bool) -> &mut Self {
        self.world_mut().get_resource_or_init::<EditorToggles>().0.push(Toggle { label: label.to_owned(), key, on });
        self
    }
}
