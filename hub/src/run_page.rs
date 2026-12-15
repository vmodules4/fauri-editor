//! The Run section: the project's own actions (`project.ron`), each a card with what it runs
//! and its button; the action run after each import, with its switch; the devices connected.

use bevy::prelude::*;

use crate::Does;
use crate::page::Shown;
use crate::ui::{DIM, GOOD, busy_chip, button, card, chip, heading, note, quiet};

pub fn fill(list: &mut ChildSpawnerCommands, shown: &Shown) {
    let project = shown.project;
    let jobs = shown.session.service.view().jobs;
    heading(list, "Actions");
    for (index, action) in project.actions.iter().enumerate() {
        let busy = jobs.iter().any(|job| !job.over() && job.title == action.name && fauri_session::game::same(&job.project, shown.dir));
        let line = format!("{} {}", action.program, action.args.join(" "));
        card(list, action.name.clone(), line.trim(), |row| {
            if busy {
                busy_chip(row, "running", GOOD);
            }
            if action.detached {
                chip(row, "own window", DIM);
            }
            button(row, "Run", Does::Run(index));
        });
    }
    if project.actions.is_empty() {
        note(list, "This project names no actions: add `actions` to its project.ron (play, build, send to a device).");
    }
    if let Some(after) = &project.after_import {
        heading(list, "After each import");
        let on = shown.session.service.after_import(shown.dir);
        card(list, after.clone(), "While this is on, the action runs every time a saved .blend is imported.", |row| {
            chip(row, if on { "on" } else { "off" }, if on { GOOD } else { DIM });
            quiet(row, if on { "Turn off" } else { "Turn on" }, Does::AfterImport);
        });
    }
    if project.devices {
        heading(list, "Devices");
        note(list, shown.devices.line());
    }
}
