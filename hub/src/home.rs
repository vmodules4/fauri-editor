//! The first page: the projects - the folders with a `project.ron` found under the hub's
//! root and the ones added by hand. Open takes one into the session and shows its page.

use bevy::prelude::*;

use crate::frame::Part;
use crate::session::Session;
use crate::ui::{BAD, DIM, TEXT, button, card, chip, label, note, quiet, spacer};
use crate::{Does, Hub};

pub fn fill(node: &mut ChildSpawnerCommands, part: Part, hub: &Hub, session: &Session, updates: &crate::updates::Updates) {
    match part {
        Part::Side => {
            node.spawn(label("Fauri Hub", 18.0, TEXT));
            if let Some(list) = fauri_session::update::installed() {
                node.spawn(label(list.version, 12.0, DIM));
            }
            node.spawn(label("Pick a project to work on. Its scenes, the game and the tools are on its page.", 12.0, DIM));
        }
        Part::Head => {
            node.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|text| {
                text.spawn(label("Projects", 22.0, TEXT));
                text.spawn(label("Folders with a project.ron: the ones found and the ones you added", 12.0, DIM));
            });
            spacer(node);
            quiet(node, "Refresh", Does::Refresh);
            button(node, "Add project folder...", Does::Add);
        }
        Part::Body => {
            crate::updates::fill(node, updates);
            for (index, entry) in hub.entries.iter().enumerate() {
                let (name, line) = match &entry.project {
                    Ok(project) => (project.name.clone(), entry.dir.display().to_string()),
                    Err(error) => (format!("{} (project.ron cannot be read)", entry.dir.display()), error.clone()),
                };
                let problems = session.problems(&entry.dir).len();
                card(node, name, line, |row| {
                    if problems > 0 {
                        chip(row, &format!("{problems} problem{}", if problems == 1 { "" } else { "s" }), BAD);
                    }
                    if hub.added.contains(&entry.dir) {
                        quiet(row, "Remove from list", Does::Remove(index));
                    }
                    if entry.project.is_ok() {
                        button(row, "Open", Does::Open(index));
                    }
                });
            }
            if hub.entries.is_empty() {
                note(node, "No projects yet: add a folder that has a project.ron.");
            }
        }
    }
}
