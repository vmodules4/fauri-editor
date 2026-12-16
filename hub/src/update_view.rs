//! How a newer hub shows (`updates`): a card over the page - what was found with its buttons,
//! the download with its bar, the restart - and the foot of the sidebar with this hub's
//! version, where a look for a newer one is asked for.

use bevy::prelude::*;
use fauri_editor_ui::{Add, Button, Card, Label, Spinner, Tone, theme};
use fauri_session::update;

use crate::Does;
use crate::updates::{State, TASK, Updates};

/// The card over a page's body, when there is something to say.
pub fn fill(list: &mut ChildSpawnerCommands, updates: &Updates) {
    list.add(match &updates.shown {
        State::Quiet | State::Checking | State::Newest | State::Later(_) => None,
        State::Found(found) => {
            let pieces: Vec<&str> = found.changed.iter().map(|piece| piece.name.as_str()).collect();
            let now = update::installed().map_or_else(String::new, |list| format!("You have {}. ", list.version));
            let line = format!("{now}{} MB to download: only what changed ({}). Projects and settings stay as they are.", found.megabytes(), pieces.join(", "));
            let card = Card::new(format!("Fauri Hub {} is available", found.list.version)).line(line).edge(Tone::Accent);
            Some(card.end(Button::quiet("What's new", Does::Notes)).end(Button::quiet("Later", Does::Later)).end(Button::main("Update and restart", Does::Update)))
        }
        State::Working(version) => Some(Card::new(format!("Updating to {version}")).line("You can keep working while it downloads.").task(TASK)),
        State::Restarting(version) => Some(Card::new(format!("{version} is in place")).line("Starting the hub again... (after the job that is running, if one is)").busy()),
        State::Ready(version) => {
            let card = Card::new(format!("Fauri Hub {version} is downloaded")).line("It starts with the next launch. An open editor starts again by itself.").edge(Tone::Good);
            Some(card.end(Button::quiet("Later", Does::Later)).end(Button::main("Restart now", Does::Restart)))
        }
        State::Failed(why) => Some(Card::new("The update did not work").line(format!("{why} Nothing was changed.")).edge(Tone::Bad).end(Button::quiet("Dismiss", Does::Later)).end(Button::main("Try again", Does::Check))),
    });
}

/// The foot of the sidebar: this hub's version and what is known of a newer one.
pub fn foot(side: &mut ChildSpawnerCommands, updates: &Updates) {
    let foot = |text: String, tone: Tone| Label::new(text).size(theme::size::FOOT).tone(tone);
    let Some(now) = update::installed() else {
        side.add(foot("Built from the sources".to_owned(), Tone::Dim));
        return;
    };
    let (state, busy, button) = match &updates.shown {
        State::Quiet | State::Failed(_) => (None, None, Some(("Check for updates", Does::Check))),
        State::Checking => (None, Some("Checking for updates...".to_owned()), None),
        State::Newest => (Some(("Up to date".to_owned(), Tone::Good)), None, Some(("Check again", Does::Check))),
        State::Found(found) => (Some((format!("{} is available", found.list.version), Tone::Warn)), None, None),
        State::Later(found) => (Some((format!("{} is available", found.list.version), Tone::Warn)), None, Some(("Update and restart", Does::Update))),
        State::Working(version) | State::Restarting(version) => (None, Some(format!("Updating to {version}")), None),
        State::Ready(version) => (Some((format!("{version} is downloaded"), Tone::Good)), None, Some(("Restart now", Does::Restart))),
    };
    side.spawn(Node { margin: UiRect::top(Val::Px(8.0)), flex_shrink: 0.0, align_items: AlignItems::FlexStart, ..theme::column(5.0) }).with_children(|column| {
        column.add(foot(format!("Fauri Hub {}", now.version), Tone::Dim));
        column.add(state.map(|(text, tone)| foot(text, tone)));
        if let Some(text) = busy {
            column.spawn(theme::row()).with_children(|row| {
                row.add(Spinner::small(Tone::Dim)).add(foot(text, Tone::Dim));
            });
        }
        column.add(button.map(|(text, does)| Button::small(text, does)));
    });
}
