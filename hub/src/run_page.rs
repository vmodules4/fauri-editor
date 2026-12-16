//! The Run section: the project's own actions (`project.ron`), each a card with what it runs
//! and its button; the game built for this computer (`desktop`); the action run after each
//! import, with its switch; the devices connected. What takes time shows its bar on its card.

use bevy::prelude::*;
use fauri_editor_ui::{Add, Button, Card, Chip, Heading, Note, Switch, Tone};
use fauri_session::JobState;

use crate::Does;
use crate::page::Shown;
use crate::session::task;

pub fn fill(list: &mut ChildSpawnerCommands, shown: &Shown) {
    let project = shown.project;
    list.add(Heading::new("Actions"));
    for (index, action) in project.actions.iter().enumerate() {
        let job = shown.job(|job| job.title == action.name);
        let line = format!("{} {}", action.program, action.args.join(" "));
        let card = Card::new(action.name.clone()).line(line.trim());
        let card = match &job {
            // Its build says how far it is; then it runs.
            Some(job) if job.part.is_some() => card.task(task(job)),
            Some(job) if job.state == JobState::Queued => card.end(Chip::new("waiting", Tone::Dim)),
            Some(_) => card.end(Chip::busy("running")),
            None => card,
        };
        list.add(card.end(action.detached.then(|| Chip::new("own window", Tone::Dim))).end(Button::main("Run", Does::Run(index))));
    }
    if project.actions.is_empty() {
        list.add(Note::new("This project names no actions: add `actions` to its project.ron (play, build, send to a device)."));
    }
    if let Some(desktop) = &project.desktop {
        list.add(Heading::new("This computer"));
        let line = format!("{} as it ships (cargo build --release -p {}), in dist/ with its assets: a folder that runs without Cargo.", project.name, desktop.package);
        match shown.job(|job| job.title == "Build and run" || job.title == "Build for this computer") {
            Some(job) => list.add(Card::new("Building the game").line(line).task(task(&job))),
            None => list.add(Card::new("Build").line(line).end(Button::quiet("Build", Does::Desktop(false))).end(Button::main("Build and run", Does::Desktop(true)))),
        };
        let built = shown.session.service.game(shown.dir).and_then(|game| fauri_session::desktop::executable(&game).ok()).filter(|exe| exe.is_file());
        list.add(built.map(|exe| Card::new("Built game").line(exe.display().to_string()).end(Button::quiet("Open folder", Does::Folder)).end(Button::main("Play", Does::Play))));
    }
    if let Some(after) = &project.after_import {
        list.add(Heading::new("After each import"));
        let on = shown.session.service.after_import(shown.dir);
        list.add(Card::new(after.clone()).line("While this is on, the action runs every time a saved .blend is imported.").end(Switch::new(on, Does::AfterImport)));
    }
    if project.devices {
        list.add(Heading::new("Devices")).add(Note::new(shown.devices.line()));
    }
}
