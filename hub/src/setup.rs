//! The Setup section: Blender first - what is being done with it right now (a spinner card),
//! the one in use and whether it is ready, every Blender this machine has (one that is new
//! enough is taken with a button: only the add-ons go into it), the search of the disks and a
//! file picked by hand for one that is not listed, and the hub's own download for a machine
//! with none - then where the engine's own programs are.

use bevy::prelude::*;
use fauri_session::game::same;
use fauri_session::{blenders, compiler, toolchain};

use crate::Does;
use crate::page::Shown;
use crate::ui::{BAD, DIM, GOOD, WARN, button, card, chip, heading, note, quiet, working};

/// The session's job that sets a Blender up or installs the hub's own, while it runs or waits.
pub fn blender_job(shown: &Shown) -> Option<fauri_session::Job> {
    shown.session.service.view().jobs.into_iter().find(|job| !job.over() && same(&job.project, shown.dir) && (job.title.starts_with("Set up ") || job.title.starts_with("Install Blender")))
}

pub fn fill(list: &mut ChildSpawnerCommands, shown: &Shown) {
    let Some(scan) = &shown.machine.shown else {
        working(list, "Looking at what this machine has", "The Blenders installed and the engine's programs.");
        return;
    };
    // What takes time is said first, where the eye is.
    let job = blender_job(shown);
    if let Some(job) = &job {
        working(list, job.title.clone(), if job.text.is_empty() { "Blender is started without its window to put the add-ons in; this takes a little while.".to_owned() } else { job.text.clone() });
    }
    if scan.searching {
        working(list, "Searching the disks for Blender", "Copies unpacked by hand, a few folders deep on every fixed disk. They are added to the list below.");
    }
    heading(list, "Blender in use");
    match &scan.used {
        Some(blender) => {
            let found = scan.found.iter().position(|found| same(&found.exe, blender));
            let name = found.map_or_else(|| "Blender".to_owned(), |index| scan.found[index].name());
            card(list, name, blender.display().to_string(), |row| match (scan.ready, found) {
                (true, _) => chip(row, "ready", GOOD),
                (false, Some(_)) if job.is_some() => chip(row, "being set up", DIM),
                (false, Some(index)) if scan.found[index].fits() => {
                    chip(row, "add-ons not set up", WARN);
                    button(row, "Set up add-ons", Does::Use(index));
                }
                (false, _) => chip(row, &format!("needs {}", blenders::wanted()), BAD),
            });
        }
        None => card(list, "No Blender is chosen", "Take one from the list below, or let the hub download its own.", |row| chip(row, "not set up", WARN)),
    }

    heading(list, "On this machine");
    for (index, found) in scan.found.iter().enumerate() {
        let used = scan.used.as_ref().is_some_and(|used| same(used, &found.exe));
        card(list, format!("{}  ({})", found.name(), found.from), found.exe.display().to_string(), |row| match (used, found.fits()) {
            (true, _) => chip(row, "in use", GOOD),
            (false, true) if job.is_some() => chip(row, "wait", DIM),
            (false, true) => {
                chip(row, "add-ons only", DIM);
                button(row, "Use this one", Does::Use(index));
            }
            (false, false) => chip(row, &format!("too old: needs {}", blenders::wanted()), BAD),
        });
    }
    if scan.found.is_empty() && !scan.searching {
        note(list, "No Blender found: not installed, not in Steam, not unpacked a few folders deep on a disk.");
    }
    card(list, "Not in the list?", "Search the disks again (a copy unpacked since), or pick its blender.exe yourself. Only the add-ons go into it.", |row| {
        if !scan.searching {
            quiet(row, "Search disks", Does::Find);
        }
        quiet(row, "Choose file...", Does::Pick);
    });
    if !scan.own && job.is_none() {
        let line = format!("Blender {} ({} download), kept in the hub's own folder with its own settings: no other Blender is touched.", toolchain::BLENDER_VERSION, toolchain::BLENDER.size);
        card(list, "The hub's own Blender", line, |row| quiet(row, "Download and install", Does::Install));
    }
    note(list, "The add-ons: Fauri Export (the engine's own, from this hub) and Skein (the components panel, 33 KB download when missing).");

    heading(list, "Compiler");
    let installing = shown.session.service.view().jobs.into_iter().find(|job| !job.over() && job.title.starts_with("Install the compiler"));
    match (&scan.compiler, installing) {
        (_, Some(job)) => working(list, job.title.clone(), if job.text.is_empty() { "Waiting for the jobs before it.".to_owned() } else { job.text.clone() }),
        (Some(line), None) => card(list, "Rust", line.clone(), |row| match scan.compiler_lacks {
            None => chip(row, "ready", GOOD),
            Some(_) => chip(row, "not complete", WARN),
        }),
        (None, None) => {
            let line = format!("Rust {} ({}), kept in the hub's own folder: nothing is put into the system. Needed to play and build a game from its code.", compiler::RUST_VERSION, compiler::DOWNLOAD);
            card(list, "No Rust on this machine", line, |row| quiet(row, "Download and install", Does::InstallCompiler));
        }
    }
    if let Some(lacks) = scan.compiler_lacks.filter(|_| scan.compiler.is_some()) {
        note(list, format!("Before a game can be built: {lacks}."));
    }

    heading(list, "The engine's programs");
    for (name, place) in &scan.programs {
        card(list, *name, place.clone(), |_| {});
    }
}
