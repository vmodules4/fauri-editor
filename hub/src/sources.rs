//! The Scenes and the Prefabs sections: the project's files made in Blender, of that kind.
//! On top, the new one: the name the keyboard types and the button that makes it (Enter does
//! the same). Then each file with what goes on with it and its two buttons - Open (Blender
//! and the editor side by side) and Editor (the editor alone, for a look).

use bevy::prelude::*;
use fauri_editor_ui::{Accepts, Add, Button, Card, Chip, Field, Label, Note, Tone, theme};
use fauri_session::JobState;
use fauri_session::create::{self, Kind};
use fauri_session::sources::Source;

use crate::page::Shown;
use crate::{Does, Section};

/// The kind of file a source becomes: a prefab under `prefabs/`, else a scene.
pub fn kind_of(source: &Source) -> Kind {
    if source.target.starts_with("prefabs/") { Kind::Prefab } else { Kind::Scene }
}

/// The field of the new file's name.
pub const NAME: &str = "name";

pub fn fill(list: &mut ChildSpawnerCommands, shown: &Shown, kind: Kind) {
    let word = kind.word();
    if let Some(scan) = shown.machine.shown.as_ref().filter(|scan| !scan.ready) {
        let line = if scan.used.is_some() { "The Blender in use has no add-ons of this hub yet." } else { "Scenes and prefabs are made in Blender: choose one this machine has, or let the hub download its own." };
        list.add(Card::new("Blender is not set up").line(line).edge(Tone::Warn).end(Button::main("Go to Setup", Does::Go(Section::Setup))));
    }
    let name = shown.fields.text(NAME).trim();
    // Where the new file would go, or why that name will not do.
    let place = shown.session.service.game(shown.dir).filter(|_| !name.is_empty()).map(|game| create::place(&game, kind, name).map(|blend| game.relative(&blend)));
    list.spawn(theme::row()).with_children(|row| {
        row.add(Field::new(NAME, format!("type the new {word}'s name"), Accepts::Name)).add(Button::main(format!("Create {word}"), Does::New(kind)));
        row.add(match place {
            Some(Ok(file)) => Label::new(format!("{file}  [Enter]")).dim(),
            Some(Err(error)) => Label::new(error).tone(Tone::Warn),
            None => Label::new("letters, digits and _").dim(),
        });
    });
    let view = shown.session.service.view();
    let all = shown.session.service.sources(shown.dir);
    let mut listed = 0;
    for (index, source) in all.iter().enumerate().filter(|(_, source)| kind_of(source) == kind) {
        listed += 1;
        let file = source.blend.strip_prefix(shown.dir).unwrap_or(&source.blend).to_string_lossy().replace('\\', "/");
        let name = source.blend.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let made = format!("New {word} {name}");
        let state = match shown.job(|job| job.title.ends_with(&file) || job.title == made) {
            Some(job) if job.title == made => Some(Chip::busy("being made")),
            Some(job) if job.state == JobState::Running => Some(Chip::busy("importing")),
            Some(_) => Some(Chip::new("waiting", Tone::Dim)),
            None => view.problems.iter().any(|(_, problem)| problem.key == format!("import:{}", source.source)).then(|| Chip::new("problem", Tone::Bad)),
        };
        list.add(Card::new(name).line(format!("{file}  ->  {}", source.target)).end(state).end(Button::quiet("Editor", Does::View(index))).end(Button::main("Open", Does::Source(index))));
    }
    if listed == 0 {
        list.add(Note::new(format!("No {word}s made in Blender yet: type a name above and press Create {word}.")));
    }
}
