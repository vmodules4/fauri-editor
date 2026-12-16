//! A newer hub (`fauri_session::update`): looked for when the hub starts, every few hours and
//! when the person asks; offered in a banner over the page (`update_view`); downloaded with
//! its progress shown, put in place while the hub runs, and then the hub starts itself again
//! on the page it was on. An open editor starts again by itself when it sees its program
//! replaced. With `fauri set updates auto` a newer hub is downloaded without asking and only
//! the restart is offered; with `off`, and in an unattended run, it is looked for only when
//! asked. A hub built from the sources is not updated.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use fauri_session::tools::Updates as Mode;
use fauri_session::update::{self, Step, Update};

use crate::session::Session;
use crate::{Does, Hub, Page, Section};

/// How often a newer hub is looked for.
const EVERY: Duration = Duration::from_secs(4 * 60 * 60);
/// How long "Restarting" shows before the hub goes, in seconds: long enough to read.
const GOING: f32 = 0.8;

#[derive(Clone, PartialEq, Default)]
pub enum State {
    /// Nothing to say.
    #[default]
    Quiet,
    /// The person asked: being looked for.
    Checking,
    /// The person asked, and this is the newest.
    Newest,
    Found(Update),
    /// Found, and put off: only the sidebar says so.
    Later(Update),
    /// Being downloaded: the piece, the bytes there, of how many.
    Working { version: String, piece: String, done: u64, of: u64 },
    Placing(String),
    /// In place: that version starts with the next launch.
    Ready(String),
    /// In place, and the hub is about to start itself again.
    Restarting(String),
    Failed(String),
}

impl State {
    /// What kind of thing is shown: a change of it builds the page again, numbers do not.
    pub fn kind(&self) -> u8 {
        match self {
            State::Quiet => 0,
            State::Checking => 1,
            State::Newest => 2,
            State::Found(_) => 3,
            State::Later(_) => 4,
            State::Working { .. } => 5,
            State::Placing(_) => 6,
            State::Ready(_) => 7,
            State::Restarting(_) => 8,
            State::Failed(_) => 9,
        }
    }
}

#[derive(Default)]
struct Shared {
    state: State,
    /// The person asked to look now.
    asked: bool,
}

#[derive(Resource, Default)]
pub struct Updates {
    shared: Arc<Mutex<Shared>>,
    pub shown: State,
    /// When "Restarting" came up.
    going: Option<f32>,
    /// `--update`: a newer hub is installed as soon as it is found, as if its button was pressed.
    pub at_once: bool,
}

fn set(shared: &Mutex<Shared>, state: State) {
    if let Ok(mut shared) = shared.lock() {
        shared.state = state;
    }
}

/// Downloads `found` and puts it in place; `restart`: the hub then starts itself again.
fn install(shared: &Arc<Mutex<Shared>>, found: &Update, restart: bool) {
    let version = found.list.version.clone();
    set(shared, State::Working { version: version.clone(), piece: String::new(), done: 0, of: found.bytes() });
    let result = update::apply(found, &mut |step| {
        set(shared, match step {
            Step::Downloading { piece, done, of } => State::Working { version: version.clone(), piece, done, of },
            Step::Placing => State::Placing(version.clone()),
        });
    });
    set(shared, match result {
        Ok(()) if restart => State::Restarting(version),
        Ok(()) => State::Ready(version),
        Err(why) => State::Failed(why),
    });
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Updates>().add_systems(Startup, watch).add_systems(Update, (show, press, restart, crate::update_view::animate));
}

/// The thread that looks: at the start and every few hours by itself, at once when asked.
fn watch(updates: Res<Updates>) {
    update::tidy();
    if update::home().is_none() {
        return;
    }
    let shared = updates.shared.clone();
    let alone = !fauri_session::launch::unattended() || updates.at_once;
    std::thread::spawn(move || {
        let mut due = Instant::now();
        loop {
            let (asked, idle) = shared.lock().map(|mut shared| (std::mem::take(&mut shared.asked), matches!(shared.state, State::Quiet | State::Newest | State::Failed(_)))).unwrap_or_default();
            let mode = update::mode();
            if asked || (alone && idle && mode != Mode::Off && Instant::now() >= due) {
                due = Instant::now() + EVERY;
                if asked {
                    set(&shared, State::Checking);
                }
                match update::check() {
                    Ok(Some(found)) if mode == Mode::Auto && !asked => install(&shared, &found, false),
                    Ok(Some(found)) => set(&shared, State::Found(found)),
                    Ok(None) if asked => set(&shared, State::Newest),
                    Err(why) if asked => set(&shared, State::Failed(why)),
                    // Nobody asked: no network is no news, the next look may have it.
                    Ok(None) | Err(_) => {}
                }
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    });
}

fn show(mut updates: ResMut<Updates>, mut hub: ResMut<Hub>) {
    let now = updates.shared.lock().map(|shared| shared.state.clone()).unwrap_or_default();
    if let (true, State::Found(found)) = (updates.at_once, &now) {
        let (shared, found) = (updates.shared.clone(), found.clone());
        set(&shared, State::Working { version: found.list.version.clone(), piece: String::new(), done: 0, of: found.bytes() });
        std::thread::spawn(move || install(&shared, &found, true));
        return;
    }
    if now != updates.shown {
        hub.dirty |= now.kind() != updates.shown.kind();
        updates.shown = now;
    }
}

fn press(buttons: Query<(&Interaction, &Does), Changed<Interaction>>, updates: Res<Updates>) {
    for (interaction, does) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let shared = &updates.shared;
        match (does, &updates.shown) {
            (Does::Update, State::Found(found) | State::Later(found)) => {
                let (shared, found) = (shared.clone(), found.clone());
                std::thread::spawn(move || install(&shared, &found, true));
            }
            (Does::Later, State::Found(found)) => set(shared, State::Later(found.clone())),
            (Does::Later, State::Ready(_) | State::Newest | State::Failed(_)) => set(shared, State::Quiet),
            (Does::Restart, State::Ready(version)) => set(shared, State::Restarting(version.clone())),
            (Does::Check, State::Quiet | State::Newest | State::Failed(_) | State::Later(_)) => {
                if let Ok(mut shared) = shared.lock() {
                    (shared.asked, shared.state) = (true, State::Checking);
                }
            }
            (Does::Notes, State::Found(found) | State::Later(found)) => {
                let _ = fauri_session::launch::folder(std::path::Path::new(&update::notes(&found.list.version)));
            }
            _ => {}
        }
    }
}

/// The hub starts itself again on the page it is on, once the session's jobs are done.
fn restart(time: Res<Time>, mut updates: ResMut<Updates>, hub: Res<Hub>, session: Res<Session>, mut exit: MessageWriter<AppExit>) {
    if !matches!(updates.shown, State::Restarting(_)) {
        updates.going = None;
        return;
    }
    let since = *updates.going.get_or_insert(time.elapsed_secs());
    let busy = session.service.view().jobs.iter().any(|job| !job.over());
    if busy || time.elapsed_secs() - since < GOING {
        return;
    }
    let Ok(program) = std::env::current_exe() else { return };
    let mut command = std::process::Command::new(program);
    // What it was started with, but for where it is now (said anew below) and `--update`.
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" | "--session" | "--section" => drop(args.next()),
            "--update" => {}
            _ => drop(command.arg(arg)),
        }
    }
    if let Some(root) = &hub.root {
        command.arg("--root").arg(root);
    }
    if let Some(entry) = match hub.page {
        Page::Project(index) => hub.entries.get(index),
        Page::Projects => None,
    } {
        let section = match hub.section {
            Section::Scenes => "scenes",
            Section::Prefabs => "prefabs",
            Section::Run => "run",
            Section::Setup => "setup",
            Section::Problems => "problems",
        };
        command.arg("--session").arg(&entry.dir).args(["--section", section]);
    }
    match command.spawn() {
        Ok(_) => drop(exit.write(AppExit::Success)),
        Err(error) => set(&updates.shared, State::Failed(format!("the new hub did not start: {error}"))),
    }
}
