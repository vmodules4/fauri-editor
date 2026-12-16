//! The Run section: the project's own actions (`project.ron`), each a card with what it runs
//! and its button; the game built for this computer (`desktop`); the action run after each
//! import, with its switch; the devices connected.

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
    if let Some(desktop) = &project.desktop {
        heading(list, "This computer");
        let building = jobs.iter().any(|job| !job.over() && (job.title == "Build and run" || job.title == "Build for this computer") && fauri_session::game::same(&job.project, shown.dir));
        let built = shown.session.service.game(shown.dir).and_then(|game| fauri_session::desktop::executable(&game).ok()).filter(|exe| exe.is_file());
        let line = format!("{} as it ships (cargo build --release -p {}), in dist/ with its assets: a folder that runs without Cargo.", project.name, desktop.package);
        card(list, "Build", line, |row| {
            if building {
                busy_chip(row, "building", GOOD);
            } else {
                quiet(row, "Build", Does::Desktop(false));
                button(row, "Build and run", Does::Desktop(true));
            }
        });
        if let Some(exe) = built {
            card(list, "Built game", exe.display().to_string(), |row| {
                quiet(row, "Open folder", Does::Folder);
                button(row, "Run", Does::Play);
            });
        }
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
