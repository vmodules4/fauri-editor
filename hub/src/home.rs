//! The first page: the projects - the folders with a `project.ron` found under the hub's
//! root, the ones added by hand, the new ones and the ones taken from Git (`get`). Open takes one into the
//! session and shows its page.

use bevy::prelude::*;
use fauri_editor_ui::{Add, Button, Card, Chip, Label, Note, Spacer, Title, Tone, theme};

use crate::frame::Part;
use crate::get::Get;
use crate::session::Session;
use crate::{Does, Hub};

pub fn fill(node: &mut ChildSpawnerCommands, part: Part, hub: &Hub, session: &Session, get: &Get) {
    match part {
        Part::Side => {
            node.add(Label::new("Fauri Hub").size(theme::size::NAME));
            node.add(Label::new("Pick a project to work on. Its scenes, the game and the tools are on its page.").dim());
        }
        Part::Head => {
            node.add(Title::new("Projects", "The games on this machine")).add(Spacer);
            node.add(Button::quiet("Refresh", Does::Refresh)).add(Button::quiet("Get from Git...", Does::Get)).add(Button::quiet("New game...", Does::NewGame)).add(Button::main("Add project folder...", Does::Add));
        }
        Part::Body => {
            crate::get::fill(node, get);
            for (index, entry) in hub.entries.iter().enumerate() {
                let (name, line) = match &entry.project {
                    Ok(project) => (project.name.clone(), entry.dir.display().to_string()),
                    Err(error) => (format!("{} (project.ron cannot be read)", entry.dir.display()), error.clone()),
                };
                let problems = session.problems(&entry.dir).len();
                node.add(
                    Card::new(name)
                        .line(line)
                        .end((problems > 0).then(|| Chip::new(format!("{problems} problem{}", if problems == 1 { "" } else { "s" }), Tone::Bad)))
                        .end(hub.added.contains(&entry.dir).then(|| Button::quiet("Remove from list", Does::Remove(index))))
                        .end(entry.project.is_ok().then(|| Button::main("Open", Does::Open(index)))),
                );
            }
            if hub.entries.is_empty() {
                node.add(Note::new("No projects yet: make a new game, get one from Git, or add a folder that has a project.ron."));
            }
        }
    }
}
