//! What this machine has for the hub to work with: the Blender in use and whether its add-ons
//! are this hub's, every other Blender found (`fauri_session::blenders`), and the engine's own
//! programs. Looked at on a thread of its own (a Blender may have to be asked for its
//! version): when a project's page opens, when a job of the session ends, and when asked.
//! The first look ever also searches the disks for Blenders unpacked by hand
//! (`blenders::search`, seconds); later that is done by the Setup page's button. While a look
//! or a search goes on the page says so ([`Machine::busy`], [`Scan::searching`]).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use fauri_editor_ui::{Progress, Tasks};
use fauri_session::blenders::{self, Found};
use fauri_session::{Game, compiler, toolchain, tools};

use crate::session::Session;
use crate::{Hub, Page};

/// The bar of the search.
pub const SEARCH: &str = "search";

#[derive(Clone, Default, PartialEq)]
pub struct Scan {
    pub found: Vec<Found>,
    /// The Blender in use.
    pub used: Option<PathBuf>,
    /// Why there is none.
    pub why: String,
    /// The Blender in use fits and has this hub's add-ons.
    pub ready: bool,
    /// The hub's own Blender is installed.
    pub own: bool,
    /// The compiler in use, as a line; why a game cannot be built with it yet.
    pub compiler: Option<String>,
    pub compiler_lacks: Option<&'static str>,
    /// The engine's programs, as lines for the person: name, where.
    pub programs: Vec<(&'static str, String)>,
    /// The disks are being searched for more Blenders.
    pub searching: bool,
}

#[derive(Resource, Default)]
pub struct Machine {
    answer: Arc<Mutex<Option<Scan>>>,
    looking: Arc<AtomicBool>,
    /// The next look searches the disks too.
    search: Arc<AtomicBool>,
    /// What the last look was for: the page and how many jobs had ended.
    seen: Option<(usize, usize)>,
    /// The last answer; none before the first.
    pub shown: Option<Scan>,
}

impl Machine {
    /// Look again at the next chance (something was chosen by hand).
    pub fn stale(&mut self) {
        self.seen = None;
    }

    /// Look again, and search the disks for Blenders unpacked by hand.
    pub fn find(&mut self) {
        self.search.store(true, Ordering::Relaxed);
        self.seen = None;
    }

    /// A look goes on, or none was finished yet.
    pub fn busy(&self) -> bool {
        self.looking.load(Ordering::Relaxed) || self.shown.as_ref().is_none_or(|scan| scan.searching)
    }
}

fn scan(game: Option<Game>) -> Scan {
    let used = tools::blender();
    let place = |found: Result<PathBuf, String>| found.map_or_else(|error| error, |file| file.display().to_string());
    let editor = tools::built_editor().map_or_else(|| "built and run by Cargo from the engine's sources".to_owned(), |file| file.display().to_string());
    let converter = game.as_ref().map_or_else(String::new, |game| place(tools::converter(game)));
    Scan {
        found: blenders::find(),
        ready: used.as_ref().is_ok_and(|blender| blenders::refusal(blender).is_none() && toolchain::prepared(blender)),
        own: toolchain::managed().is_ok_and(|exe| exe.is_file()),
        compiler: compiler::find().map(|_| compiler::line()),
        compiler_lacks: compiler::lacks(),
        why: used.as_ref().err().cloned().unwrap_or_default(),
        used: used.ok(),
        programs: vec![("Editor", editor), ("Converter", converter), ("Command (fauri)", place(tools::fauri())), ("Blender scripts", place(tools::scripts()))],
        searching: false,
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Machine>().add_systems(Update, watch);
}

fn watch(mut machine: ResMut<Machine>, mut hub: ResMut<Hub>, session: Res<Session>, mut tasks: ResMut<Tasks>) {
    if machine.shown.as_ref().is_some_and(|scan| scan.searching) {
        tasks.set(SEARCH, Progress::new("Copies unpacked by hand, a few folders deep on every fixed disk", None));
    } else {
        tasks.end(SEARCH);
    }
    let Page::Project(index) = hub.page else { return };
    let ended = session.service.view().jobs.iter().filter(|job| job.over()).count();
    if machine.seen != Some((index, ended)) && !machine.looking.swap(true, Ordering::Relaxed) {
        machine.seen = Some((index, ended));
        let game = hub.entries.get(index).and_then(|entry| session.service.game(&entry.dir));
        let (answer, looking, search) = (machine.answer.clone(), machine.looking.clone(), machine.search.clone());
        std::thread::spawn(move || {
            let say = |found: Scan| {
                if let Ok(mut answer) = answer.lock() {
                    *answer = Some(found);
                }
            };
            // What is known at once first; the disks, when they are to be searched, after it.
            let wanted = search.swap(false, Ordering::Relaxed) || !tools::Settings::load().searched;
            say(Scan { searching: wanted, ..scan(game.clone()) });
            if wanted {
                blenders::search();
                say(scan(game));
            }
            looking.store(false, Ordering::Relaxed);
        });
    }
    let answer = machine.answer.lock().ok().and_then(|mut answer| answer.take());
    if let Some(answer) = answer.filter(|answer| machine.shown.as_ref() != Some(answer)) {
        machine.shown = Some(answer);
        hub.dirty = true;
    }
}
