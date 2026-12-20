//! The Setup section: Blender first - what is being done with it right now (its bar), the one
//! in use and whether it is ready, every Blender this machine has (one that is new enough is
//! taken with a button: only the add-ons go into it), the search of the disks and a file
//! picked by hand for one that is not listed, and the hub's own download for a machine with
//! none - then the compiler, and where the engine's own programs are.

use bevy::prelude::*;
use fauri_editor_ui::words::text;
use fauri_editor_ui::{Add, Button, Card, Chip, Heading, Loc, Note, Tone, key};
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
        list.add(Card::new(key("setup-looking")).line(key("setup-looking-line")).busy());
        return;
    };
    blender(list, scan, blender_job(shown));
    rust(list, scan, compiler_job(shown));
    list.add(Heading::new(key("setup-programs")));
    for (name, place) in &scan.programs {
        list.add(Card::new(*name).line(place.clone()));
    }
}

fn blender(list: &mut ChildSpawnerCommands, scan: &Scan, job: Option<Job>) {
    // What takes time is said first, where the eye is.
    list.add(job.as_ref().map(|job| Card::new(job.title.clone()).task(task(job))));
    list.add(scan.searching.then(|| Card::new(key("setup-searching")).line(key("setup-searching-line")).task(SEARCH)));
    list.add(Heading::new(key("setup-blender-in-use")));
    match &scan.used {
        Some(used) => {
            let found = scan.found.iter().position(|found| same(&found.exe, used));
            let name = found.map_or_else(|| "Blender".to_owned(), |index| scan.found[index].name());
            let card = Card::new(name).line(used.display().to_string());
            list.add(match (scan.ready, found) {
                (true, _) => card.end(Chip::new(key("state-ready"), Tone::Good)),
                (false, Some(_)) if job.is_some() => card.end(Chip::new(key("setup-being-set-up"), Tone::Dim)),
                (false, Some(index)) if scan.found[index].fits() => card.end(Chip::new(key("setup-addons-missing"), Tone::Warn)).end(Button::main(key("setup-set-up-addons"), Does::Use(index))),
                (false, _) => card.end(Chip::new(Loc::new("setup-needs").with("version", blenders::wanted().to_string()), Tone::Bad)),
            });
        }
        None => {
            list.add(Card::new(key("setup-none-chosen")).line(key("setup-none-chosen-line")).end(Chip::new(key("setup-not-set-up"), Tone::Warn)));
        }
    }

    list.add(Heading::new(key("setup-on-machine")));
    for (index, found) in scan.found.iter().enumerate() {
        let used = scan.used.as_ref().is_some_and(|used| same(used, &found.exe));
        let card = Card::new(format!("{}  ({})", found.name(), found.from)).line(found.exe.display().to_string());
        list.add(match (used, found.fits()) {
            (true, _) => card.end(Chip::new("in use", Tone::Good)),
            (false, true) if job.is_some() => card.end(Chip::new("wait", Tone::Dim)),
            (false, true) => card.end(Chip::new(key("setup-addons-only"), Tone::Dim)).end(Button::main(key("setup-use"), Does::Use(index))),
            (false, false) => card.end(Chip::new(format!("too old: needs {}", blenders::wanted()), Tone::Bad)),
        });
    }
    if scan.found.is_empty() && !scan.searching {
        list.add(Note::new(key("setup-none-found")));
    }
    let search = (!scan.searching).then(|| Button::quiet(key("setup-search"), Does::Find));
    list.add(Card::new(key("setup-not-listed")).line(key("setup-not-listed-line")).end(search).end(Button::quiet(key("setup-choose-file"), Does::Pick)));
    if !scan.own && job.is_none() {
        let line = text(&Loc::new("setup-own-blender-line").with("version", toolchain::BLENDER_VERSION.to_string()).with("size", toolchain::BLENDER.size().to_string()));
        list.add(Card::new(key("setup-own-blender")).line(line).end(Button::quiet(key("setup-download"), Does::Install)));
    }
    list.add(Note::new(key("setup-addons-note")));
}

fn rust(list: &mut ChildSpawnerCommands, scan: &Scan, job: Option<Job>) {
    list.add(Heading::new(key("setup-compiler")));
    list.add(match (&scan.compiler, job) {
        (_, Some(job)) => Card::new(job.title.clone()).task(task(&job)),
        (Some(line), None) => Card::new("Rust").line(line.clone()).end(match scan.compiler_lacks {
            None => Chip::new(key("state-ready"), Tone::Good),
            Some(_) => Chip::new(key("setup-not-complete"), Tone::Warn),
        }),
        (None, None) => {
            let line = text(&Loc::new("setup-rust-line").with("version", compiler::RUST_VERSION.to_string()).with("size", compiler::DOWNLOAD.to_string()));
            Card::new(key("setup-no-rust")).line(line).end(Button::quiet(key("setup-download"), Does::InstallCompiler))
        }
    });
    if let Some(lacks) = scan.compiler_lacks.filter(|_| scan.compiler.is_some()) {
        list.add(Note::new(Loc::new("setup-lacks").with("what", lacks.to_string())).tone(Tone::Warn));
    }
}
