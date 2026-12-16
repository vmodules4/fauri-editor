//! The Setup section: Blender first - what is being done with it right now (its bar), the one
//! in use and whether it is ready, every Blender this machine has (one that is new enough is
//! taken with a button: only the add-ons go into it), the search of the disks and a file
//! picked by hand for one that is not listed, and the hub's own download for a machine with
//! none - then the compiler, and where the engine's own programs are.

use bevy::prelude::*;
use fauri_editor_ui::{Add, Button, Card, Chip, Heading, Note, Tone};
use fauri_session::game::same;
use fauri_session::{Job, blenders, compiler, toolchain};

use crate::Does;
use crate::machine::{SEARCH, Scan};
use crate::page::Shown;
use crate::session::task;

/// The session's job that sets a Blender up or installs the hub's own, while it runs or waits.
fn blender_job(shown: &Shown) -> Option<Job> {
    shown.job(|job| job.title.starts_with("Set up ") || job.title.starts_with("Install Blender"))
}

fn compiler_job(shown: &Shown) -> Option<Job> {
    shown.job(|job| job.title.starts_with("Install the compiler"))
}

/// Something is being installed or looked for.
pub fn busy(shown: &Shown) -> bool {
    blender_job(shown).is_some() || compiler_job(shown).is_some() || shown.machine.shown.as_ref().is_none_or(|scan| scan.searching)
}

pub fn fill(list: &mut ChildSpawnerCommands, shown: &Shown) {
    let Some(scan) = &shown.machine.shown else {
        list.add(Card::new("Looking at what this machine has").line("The Blenders installed and the engine's programs.").busy());
        return;
    };
    blender(list, scan, blender_job(shown));
    rust(list, scan, compiler_job(shown));
    list.add(Heading::new("The engine's programs"));
    for (name, place) in &scan.programs {
        list.add(Card::new(*name).line(place.clone()));
    }
}

fn blender(list: &mut ChildSpawnerCommands, scan: &Scan, job: Option<Job>) {
    // What takes time is said first, where the eye is.
    list.add(job.as_ref().map(|job| Card::new(job.title.clone()).task(task(job))));
    list.add(scan.searching.then(|| Card::new("Searching the disks for Blender").line("They are added to the list below.").task(SEARCH)));
    list.add(Heading::new("Blender in use"));
    match &scan.used {
        Some(used) => {
            let found = scan.found.iter().position(|found| same(&found.exe, used));
            let name = found.map_or_else(|| "Blender".to_owned(), |index| scan.found[index].name());
            let card = Card::new(name).line(used.display().to_string());
            list.add(match (scan.ready, found) {
                (true, _) => card.end(Chip::new("ready", Tone::Good)),
                (false, Some(_)) if job.is_some() => card.end(Chip::new("being set up", Tone::Dim)),
                (false, Some(index)) if scan.found[index].fits() => card.end(Chip::new("add-ons not set up", Tone::Warn)).end(Button::main("Set up add-ons", Does::Use(index))),
                (false, _) => card.end(Chip::new(format!("needs {}", blenders::wanted()), Tone::Bad)),
            });
        }
        None => {
            list.add(Card::new("No Blender is chosen").line("Take one from the list below, or let the hub download its own.").end(Chip::new("not set up", Tone::Warn)));
        }
    }

    list.add(Heading::new("On this machine"));
    for (index, found) in scan.found.iter().enumerate() {
        let used = scan.used.as_ref().is_some_and(|used| same(used, &found.exe));
        let card = Card::new(format!("{}  ({})", found.name(), found.from)).line(found.exe.display().to_string());
        list.add(match (used, found.fits()) {
            (true, _) => card.end(Chip::new("in use", Tone::Good)),
            (false, true) if job.is_some() => card.end(Chip::new("wait", Tone::Dim)),
            (false, true) => card.end(Chip::new("add-ons only", Tone::Dim)).end(Button::main("Use this one", Does::Use(index))),
            (false, false) => card.end(Chip::new(format!("too old: needs {}", blenders::wanted()), Tone::Bad)),
        });
    }
    if scan.found.is_empty() && !scan.searching {
        list.add(Note::new("No Blender found: not installed, not in Steam, not unpacked a few folders deep on a disk."));
    }
    let search = (!scan.searching).then(|| Button::quiet("Search disks", Does::Find));
    list.add(Card::new("Not in the list?").line("Search the disks again (a copy unpacked since), or pick its blender.exe yourself. Only the add-ons go into it.").end(search).end(Button::quiet("Choose file...", Does::Pick)));
    if !scan.own && job.is_none() {
        let line = format!("Blender {} ({} download), kept in the hub's own folder with its own settings: no other Blender is touched.", toolchain::BLENDER_VERSION, toolchain::BLENDER.size());
        list.add(Card::new("The hub's own Blender").line(line).end(Button::quiet("Download and install", Does::Install)));
    }
    list.add(Note::new("The add-ons: Fauri Export (the engine's own, from this hub) and Skein (the components panel, 33 KB download when missing)."));
}

fn rust(list: &mut ChildSpawnerCommands, scan: &Scan, job: Option<Job>) {
    list.add(Heading::new("Compiler"));
    list.add(match (&scan.compiler, job) {
        (_, Some(job)) => Card::new(job.title.clone()).task(task(&job)),
        (Some(line), None) => Card::new("Rust").line(line.clone()).end(match scan.compiler_lacks {
            None => Chip::new("ready", Tone::Good),
            Some(_) => Chip::new("not complete", Tone::Warn),
        }),
        (None, None) => {
            let line = format!("Rust {} ({}), kept in the hub's own folder: nothing is put into the system. Needed to play and build a game from its code.", compiler::RUST_VERSION, compiler::DOWNLOAD);
            Card::new("No Rust on this machine").line(line).end(Button::quiet("Download and install", Does::InstallCompiler))
        }
    });
    if let Some(lacks) = scan.compiler_lacks.filter(|_| scan.compiler.is_some()) {
        list.add(Note::new(format!("Before a game can be built: {lacks}.")).tone(Tone::Warn));
    }
}
