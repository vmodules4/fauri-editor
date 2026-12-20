//! The Scenes and the Prefabs sections: the project's files made in Blender, of that kind.
//! On top, the new one: the name the keyboard types and the button that makes it (Enter does
//! the same). Then each file with what goes on with it and its two buttons - Open (Blender
//! and the editor side by side) and Editor (the editor alone, for a look).

use bevy::prelude::*;
use fauri_editor_ui::{Accepts, Add, Button, Card, Chip, Field, Label, Loc, Note, Tone, key, theme};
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
        let line = key(if scan.used.is_some() { "sources-no-addons" } else { "sources-no-blender" });
        list.add(Card::new(key("sources-blender-not-set-up")).line(line).edge(Tone::Warn).end(Button::main(key("sources-go-setup"), Does::Go(Section::Setup))));
    }
    let name = shown.fields.text(NAME).trim();
    // Where the new file would go, or why that name will not do.
    let place = shown.session.service.game(shown.dir).filter(|_| !name.is_empty()).map(|game| create::place(&game, kind, name).map(|blend| game.relative(&blend)));
    list.spawn(theme::row()).with_children(|row| {
        row.add(Field::new(NAME, Loc::new("sources-name-hint").with("kind", word), Accepts::Name)).add(Button::main(Loc::new("sources-create").with("kind", word), Does::New(kind)));
        row.add(match place {
            Some(Ok(file)) => Label::new(format!("{file}  [Enter]")).dim(),
            Some(Err(error)) => Label::new(error).tone(Tone::Warn),
            None => Label::new(key("sources-name-rule")).dim(),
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
            Some(job) if job.title == made => Some(Chip::busy(key("sources-being-made"))),
            Some(job) if job.state == JobState::Running => Some(Chip::busy(key("sources-importing"))),
            Some(_) => Some(Chip::new(key("state-waiting"), Tone::Dim)),
            None => view.problems.iter().any(|(_, problem)| problem.key == format!("import:{}", source.source)).then(|| Chip::new(key("sources-problem"), Tone::Bad)),
        };
        list.add(Card::new(name).line(format!("{file}  ->  {}", source.target)).end(state).end(Button::quiet(key("sources-editor"), Does::View(index))).end(Button::main(key("sources-open"), Does::Source(index))));
    }
    if listed == 0 {
        list.add(Note::new(Loc::new("sources-empty").with("kind", word)));
    }
}
