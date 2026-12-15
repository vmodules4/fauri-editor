//! The Scenes and the Prefabs sections: the project's files made in Blender, of that kind.
//! On top, the new one: the name the keyboard types and the button that makes it (Enter does
//! the same). Then each file with what goes on with it and its two buttons - Open (Blender
//! and the editor side by side) and Editor (the editor alone, for a look).

use bevy::prelude::*;
use fauri_session::JobState;
use fauri_session::create::{self, Kind};
use fauri_session::sources::Source;

use crate::page::Shown;
use crate::ui::{BAD, DIM, GOOD, WARN, busy_chip, button, card, chip, field, label, note, quiet};
use crate::{Does, Section};

/// The kind of file a source becomes: a prefab under `prefabs/`, else a scene.
pub fn kind_of(source: &Source) -> Kind {
    if source.target.starts_with("prefabs/") { Kind::Prefab } else { Kind::Scene }
}

pub fn fill(list: &mut ChildSpawnerCommands, shown: &Shown, kind: Kind) {
    let word = kind.word();
    if let Some(scan) = shown.machine.shown.as_ref().filter(|scan| !scan.ready) {
        let line = if scan.used.is_some() { "The Blender in use has no add-ons of this hub yet." } else { "Scenes and prefabs are made in Blender: choose one this machine has, or let the hub download its own." };
        card(list, "Blender is not set up", line, |row| button(row, "Go to Setup", Does::Go(Section::Setup)));
    }
    let name = shown.hub.name.trim();
    // Where the new file would go, or why that name will not do.
    let place = shown.session.service.game(shown.dir).filter(|_| !name.is_empty()).map(|game| create::place(&game, kind, name).map(|blend| game.relative(&blend)));
    list.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|row| {
        field(row, &shown.hub.name, &format!("type the new {word}'s name"));
        button(row, &format!("Create {word}"), Does::New(kind));
        match place {
            Some(Ok(file)) => row.spawn(label(format!("{file}  [Enter]"), 12.0, DIM)),
            Some(Err(error)) => row.spawn(label(error, 12.0, WARN)),
            None => row.spawn(label("letters, digits and _", 12.0, DIM)),
        };
    });
    let view = shown.session.service.view();
    let all = shown.session.service.sources(shown.dir);
    let mut listed = 0;
    for (index, source) in all.iter().enumerate().filter(|(_, source)| kind_of(source) == kind) {
        listed += 1;
        let file = source.blend.strip_prefix(shown.dir).unwrap_or(&source.blend).to_string_lossy().replace('\\', "/");
        let job = view.jobs.iter().find(|job| !job.over() && job.title.ends_with(&file));
        let broken = view.problems.iter().any(|(_, problem)| problem.key == format!("import:{}", source.source));
        let name = source.blend.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        card(list, name, format!("{file}  ->  {}", source.target), |row| {
            match (job, broken) {
                (Some(job), _) if job.state == JobState::Running => busy_chip(row, "importing", GOOD),
                (Some(_), _) => chip(row, "waiting", DIM),
                (None, true) => chip(row, "problem", BAD),
                (None, false) => {}
            }
            quiet(row, "Editor", Does::View(index));
            button(row, "Open", Does::Source(index));
        });
    }
    if listed == 0 {
        note(list, format!("No {word}s made in Blender yet: type a name above and press Create {word}."));
    }
}
