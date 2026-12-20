//! The first page: the projects - the folders with a `project.ron` found under the hub's
//! root, the ones added by hand, the new ones and the ones taken from Git (`get`). Open takes one into the
//! session and shows its page.

use bevy::prelude::*;
use fauri_editor_ui::words::text;
use fauri_editor_ui::{Add, Button, Card, Chip, Label, Loc, Note, Spacer, Title, Tone, key, theme};

use crate::frame::Part;
use crate::get::Get;
use crate::session::Session;
use crate::{Does, Hub};

pub fn fill(node: &mut ChildSpawnerCommands, part: Part, hub: &Hub, session: &Session, get: &Get) {
    match part {
        Part::Side => {
            node.add(Label::new(key("home-hub-name")).size(theme::size::NAME));
            node.add(Label::new(key("home-pick")).dim());
            node.add(Button::small(crate::lang::label(), Does::Lang));
        }
        Part::Head => {
            node.add(Title::new(key("home-title"), key("home-line"))).add(Spacer);
            node.add(Button::quiet(key("home-refresh"), Does::Refresh)).add(Button::quiet(key("home-get"), Does::Get)).add(Button::quiet(key("home-new"), Does::NewGame)).add(Button::main(key("home-add"), Does::Add));
        }
        Part::Body => {
            crate::get::fill(node, get);
            for (index, entry) in hub.entries.iter().enumerate() {
                let (name, line) = match &entry.project {
                    Ok(project) => (project.name.clone(), entry.dir.display().to_string()),
                    Err(error) => (text(&Loc::new("home-unreadable").with("dir", entry.dir.display().to_string())), error.clone()),
                };
                let problems = session.problems(&entry.dir).len();
                node.add(
                    Card::new(name)
                        .line(line)
                        .end((problems > 0).then(|| Chip::new(Loc::new("home-problems").with("count", problems as f64), Tone::Bad)))
                        .end(hub.added.contains(&entry.dir).then(|| Button::quiet(key("home-remove"), Does::Remove(index))))
                        .end(entry.project.is_ok().then(|| Button::main(key("home-open"), Does::Open(index)))),
                );
            }
            if hub.entries.is_empty() {
                node.add(Note::new(key("home-empty")));
            }
        }
    }
}
