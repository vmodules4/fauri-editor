//! The Run section: the project's own actions (`project.ron`), each a card with what it runs
//! and its button; the game built for this computer (`desktop`); the action run after each
//! import, with its switch; the devices connected. What takes time shows its bar on its card.

use bevy::prelude::*;
use fauri_editor_ui::words::text;
use fauri_editor_ui::{Add, Button, Card, Chip, Heading, Loc, Note, Switch, Tone, key};
use fauri_session::JobState;

use crate::Does;
use crate::page::Shown;
use crate::session::task;

pub fn fill(list: &mut ChildSpawnerCommands, shown: &Shown) {
    let project = shown.project;
    list.add(Heading::new(key("run-actions")));
    for (index, action) in project.actions.iter().enumerate() {
        let job = shown.job(|job| job.title == action.name);
        let line = format!("{} {}", action.program, action.args.join(" "));
        let card = Card::new(action.name.clone()).line(line.trim());
        let card = match &job {
            // Its build says how far it is; then it runs.
            Some(job) if job.part.is_some() => card.task(task(job)),
            Some(job) if job.state == JobState::Queued => card.end(Chip::new(key("state-waiting"), Tone::Dim)),
            Some(_) => card.end(Chip::busy(key("state-running"))),
            None => card,
        };
        list.add(card.end(action.detached.then(|| Chip::new(key("run-own-window"), Tone::Dim))).end(Button::main(key("run-run"), Does::Run(index))));
    }
    if project.actions.is_empty() {
        list.add(Note::new(key("run-no-actions")));
    }
    if let Some(desktop) = &project.desktop {
        list.add(Heading::new(key("run-this-computer")));
        let line = text(&Loc::new("run-build-line").with("name", project.name.clone()).with("package", desktop.package.clone()));
        match shown.job(|job| job.title == "Build and run" || job.title == "Build for this computer") {
            Some(job) => list.add(Card::new(key("run-building")).line(line).task(task(&job))),
            None => list.add(Card::new(key("run-build")).line(line).end(Button::quiet(key("run-build"), Does::Desktop(false))).end(Button::main(key("run-build-and-run"), Does::Desktop(true)))),
        };
        let built = shown.session.service.game(shown.dir).and_then(|game| fauri_session::desktop::executable(&game).ok()).filter(|exe| exe.is_file());
        list.add(built.map(|exe| Card::new(key("run-built")).line(exe.display().to_string()).end(Button::quiet(key("run-open-folder"), Does::Folder)).end(Button::main(key("run-play"), Does::Play))));
    }
    if let Some(after) = &project.after_import {
        list.add(Heading::new(key("run-after-import")));
        let on = shown.session.service.after_import(shown.dir);
        list.add(Card::new(after.clone()).line(key("run-after-import-line")).end(Switch::new(on, Does::AfterImport)));
    }
    if project.devices {
        list.add(Heading::new(key("run-devices"))).add(Note::new(shown.devices.line()));
    }
}
