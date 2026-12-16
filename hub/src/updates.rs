//! A newer hub: looked for when the hub starts and every few hours (`fauri_session::update`),
//! offered as a card over the projects with its button - or installed at once, when the
//! person chose so - and put in place while the hub runs; the new one starts with the next
//! launch, which the card's Restart does. Not looked for in an unattended run, when switched
//! off (`fauri set updates off`), or by a hub built from the sources.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::prelude::*;
use fauri_session::tools::Updates as Mode;
use fauri_session::update::{self, Update};

use crate::ui::{GOOD, button, card, chip, working};
use crate::{Does, Hub};

/// How often a newer hub is looked for.
const EVERY: Duration = Duration::from_secs(4 * 60 * 60);

#[derive(Clone, PartialEq, Default)]
pub enum State {
    #[default]
    Newest,
    Found(Update),
    /// Being downloaded: what is going on.
    Working(String, String),
    /// In place: that version starts with the next launch.
    Done(String),
    Failed(String),
}

#[derive(Resource, Default)]
pub struct Updates {
    now: Arc<Mutex<State>>,
    pub shown: State,
}

fn set(now: &Mutex<State>, state: State) {
    if let Ok(mut now) = now.lock() {
        *now = state;
    }
}

/// Downloads `found` and puts it in place, saying what goes on.
fn install(now: &Arc<Mutex<State>>, found: &Update) {
    let version = found.list.version.clone();
    let title = format!("Updating to {version}");
    set(now, State::Working(title.clone(), String::new()));
    let result = update::apply(found, &mut |line| set(now, State::Working(title.clone(), line)));
    set(now, result.map_or_else(State::Failed, |()| State::Done(version)));
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Updates>().add_systems(Startup, watch).add_systems(Update, (show, press));
}

fn watch(updates: Res<Updates>) {
    update::tidy();
    if fauri_session::launch::unattended() || update::home().is_none() {
        return;
    }
    let now = updates.now.clone();
    std::thread::spawn(move || {
        loop {
            let idle = now.lock().is_ok_and(|now| matches!(*now, State::Newest | State::Failed(_)));
            match (update::mode(), idle) {
                (Mode::Off, _) | (_, false) => {}
                (mode, true) => match update::check() {
                    Ok(Some(found)) if mode == Mode::Auto => install(&now, &found),
                    Ok(Some(found)) => set(&now, State::Found(found)),
                    // No network is no news: the next look may have it.
                    Ok(None) | Err(_) => {}
                },
            }
            std::thread::sleep(EVERY);
        }
    });
}

fn show(mut updates: ResMut<Updates>, mut hub: ResMut<Hub>) {
    let now = updates.now.lock().map(|now| now.clone()).unwrap_or_default();
    if now != updates.shown {
        updates.shown = now;
        hub.dirty = true;
    }
}

fn press(buttons: Query<(&Interaction, &Does), Changed<Interaction>>, updates: Res<Updates>, mut exit: MessageWriter<AppExit>) {
    for (interaction, does) in &buttons {
        match (interaction, does, &updates.shown) {
            (Interaction::Pressed, Does::Update, State::Found(found)) => {
                let (now, found) = (updates.now.clone(), found.clone());
                std::thread::spawn(move || install(&now, &found));
            }
            (Interaction::Pressed, Does::Restart, State::Done(_)) => {
                if let Ok(hub) = std::env::current_exe() {
                    let _ = std::process::Command::new(hub).args(std::env::args().skip(1)).spawn();
                    exit.write(AppExit::Success);
                }
            }
            _ => {}
        }
    }
}

/// The card over the projects, when there is something to say.
pub fn fill(list: &mut ChildSpawnerCommands, updates: &Updates) {
    match &updates.shown {
        State::Newest => {}
        State::Found(found) => {
            let pieces: Vec<&str> = found.changed.iter().map(|piece| piece.name.as_str()).collect();
            let line = format!("{} MB to download: only what changed ({}). Projects and settings are not touched.", found.megabytes(), pieces.join(", "));
            card(list, format!("Fauri Hub {} is out", found.list.version), line, |row| button(row, "Update", Does::Update));
        }
        State::Working(title, line) => working(list, title.clone(), line.clone()),
        State::Done(version) => card(list, format!("Fauri Hub {version} is in place"), "It starts with the next launch of the hub and of the editor.", |row| {
            chip(row, "updated", GOOD);
            button(row, "Restart", Does::Restart);
        }),
        State::Failed(why) => card(list, "The update did not work", why.clone(), |_| {}),
    }
}
