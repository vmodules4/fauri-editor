//! A window operated by a script instead of a hand (testing): the same buttons, found by the
//! words on them, pressed the way the mouse presses them. The file is followed as it grows, a
//! command a line:
//!
//! * `click <button>` or `click <card> > <button>`: waits until that button is there, then
//!   presses it (`<card>`: words of the name of the card it is on); `click @<key>`: the button
//!   whose words come from that key of the tools' tables, in any language (`words`);
//! * `wait <words>`, `gone <words>`: until the window shows those words, or no longer does;
//! * `type <text>`: into the field that has the keyboard; `enter`;
//! * `shot <file.png>`: a screenshot; `sleep <seconds>`; `quit`.
//!
//! What is done goes to `<file>.log`, with the seconds it took: `12.4 wait ready`. A program
//! that starts again goes on after the last line of the log.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::PrimaryWindow;

use crate::card::Named;
use crate::words::Keyed;

#[derive(Resource)]
struct Script {
    file: PathBuf,
    /// The line to do next.
    at: usize,
    since: Option<Instant>,
}

fn log_of(file: &Path) -> PathBuf {
    file.with_extension("log")
}

/// Follows the script in `file`.
pub fn plugin(app: &mut App, file: PathBuf) {
    let at = std::fs::read_to_string(log_of(&file)).map_or(0, |log| log.lines().count());
    app.insert_resource(Script { file, at, since: None }).add_systems(PreUpdate, drive.after(bevy::ui::UiSystems::Focus));
}

#[derive(bevy::ecs::system::SystemParam)]
struct Page<'w, 's> {
    texts: Query<'w, 's, (&'static Text, &'static InheritedVisibility, Option<&'static Keyed>)>,
    buttons: Query<'w, 's, (Entity, &'static mut Interaction)>,
    children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, &'static ChildOf>,
    cards: Query<'w, 's, &'static Named>,
}

impl Page<'_, '_> {
    fn shows(&self, words: &str) -> bool {
        self.texts.iter().any(|(text, shown, keyed)| shown.get() && Self::says(text, keyed, words, false))
    }

    /// `@<key>`: the text made from that key; else the words themselves (all, or a part).
    fn says(text: &Text, keyed: Option<&Keyed>, words: &str, whole: bool) -> bool {
        match words.strip_prefix('@') {
            Some(key) => keyed.is_some_and(|keyed| keyed.0 == key),
            None if whole => text.0 == words,
            None => text.0.contains(words),
        }
    }

    fn button(&self, words: &str) -> Option<Entity> {
        let (card, words) = words.rsplit_once(" > ").map_or((None, words), |(card, words)| (Some(card), words));
        self.buttons.iter().map(|(entity, _)| entity).find(|entity| {
            let says = self.children.iter_descendants(*entity).any(|below| self.texts.get(below).is_ok_and(|(text, shown, keyed)| shown.get() && Self::says(text, keyed, words, true)));
            says && card.is_none_or(|card| self.parents.iter_ancestors(*entity).any(|above| self.cards.get(above).is_ok_and(|name| name.0.contains(card))))
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn drive(mut commands: Commands, mut script: ResMut<Script>, mut page: Page, windows: Query<Entity, With<PrimaryWindow>>, mut keys: MessageWriter<KeyboardInput>, mut exit: MessageWriter<AppExit>) {
    let Ok(text) = std::fs::read_to_string(&script.file) else { return };
    // A line counts once it is ended.
    let Some(line) = text.split_inclusive('\n').nth(script.at).filter(|line| line.ends_with('\n')).map(|line| line.trim().to_owned()) else { return };
    let since = *script.since.get_or_insert_with(Instant::now);
    let (verb, rest) = line.split_once(' ').unwrap_or((&line, ""));
    let mut press = |key: Key, text: Option<&str>| {
        if let Some(window) = windows.iter().next() {
            keys.write(KeyboardInput { key_code: KeyCode::F24, logical_key: key, state: ButtonState::Pressed, text: text.map(Into::into), repeat: false, window });
        }
    };
    let done = match verb {
        "click" => page.button(rest).is_some_and(|button| page.buttons.get_mut(button).map(|(_, mut interaction)| *interaction = Interaction::Pressed).is_ok()),
        "wait" => page.shows(rest),
        "gone" => !page.shows(rest),
        "sleep" => since.elapsed().as_secs_f32() >= rest.parse().unwrap_or(0.0),
        "type" => {
            press(Key::Character(rest.into()), Some(rest));
            true
        }
        "enter" => {
            press(Key::Enter, None);
            true
        }
        "shot" => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(rest.to_owned()));
            true
        }
        // A screenshot asked for just before is written first.
        "quit" if since.elapsed().as_secs_f32() > 1.0 => {
            exit.write(AppExit::Success);
            true
        }
        "quit" => false,
        _ => true,
    };
    if done {
        (script.at, script.since) = (script.at + 1, None);
        if let Ok(mut log) = std::fs::OpenOptions::new().create(true).append(true).open(log_of(&script.file)) {
            let _ = writeln!(log, "{:.1} {line}", since.elapsed().as_secs_f32());
        }
    }
}
