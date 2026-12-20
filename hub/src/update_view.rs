//! How a newer hub shows (`updates`): a card over the page - what was found with its buttons,
//! the download with its bar, the restart - and the foot of the sidebar with this hub's
//! version, where a look for a newer one is asked for.

use bevy::prelude::*;
use fauri_editor_ui::words::text;
use fauri_editor_ui::{Add, Button, Card, Label, Loc, Spinner, Tone, Wording, key, theme};
use fauri_session::update;

use crate::Does;
use crate::updates::{State, TASK, Updates};

/// The card over a page's body, when there is something to say.
pub fn fill(list: &mut ChildSpawnerCommands, updates: &Updates) {
    list.add(match &updates.shown {
        State::Quiet | State::Checking | State::Newest | State::Later(_) => None,
        State::Found(found) => {
            let pieces: Vec<&str> = found.changed.iter().map(|piece| piece.name.as_str()).collect();
            let now = update::installed().map_or_else(String::new, |list| text(&Loc::new("update-you-have").with("version", list.version.to_string())));
            let line = text(&Loc::new("update-found-line").with("now", now).with("size", found.megabytes() as f64).with("pieces", pieces.join(", ")));
            let card = Card::new(Loc::new("update-available-card").with("version", found.list.version.to_string())).line(line).edge(Tone::Accent);
            Some(card.end(Button::quiet(key("update-whats-new"), Does::Notes)).end(Button::quiet(key("update-later"), Does::Later)).end(Button::main(key("update-and-restart"), Does::Update)))
        }
        State::Working(version) => Some(Card::new(Loc::new("update-updating").with("version", version.to_string())).line(key("update-keep-working")).task(TASK)),
        State::Restarting(version) => Some(Card::new(Loc::new("update-in-place").with("version", version.to_string())).line(key("update-restarting-line")).busy()),
        State::Ready(version) => {
            let card = Card::new(Loc::new("update-downloaded-card").with("version", version.to_string())).line(key("update-downloaded-line")).edge(Tone::Good);
            Some(card.end(Button::quiet(key("update-later"), Does::Later)).end(Button::main(key("update-restart-now"), Does::Restart)))
        }
        State::Failed(why) => Some(Card::new(key("update-failed")).line(Loc::new("update-failed-line").with("why", why.to_string())).edge(Tone::Bad).end(Button::quiet(key("update-dismiss"), Does::Later)).end(Button::main(key("update-try-again"), Does::Check))),
    });
}

/// The foot of the sidebar: this hub's version and what is known of a newer one.
pub fn foot(side: &mut ChildSpawnerCommands, updates: &Updates) {
    let foot = |text: Wording, tone: Tone| Label::new(text).size(theme::size::FOOT).tone(tone);
    let Some(now) = update::installed() else {
        side.add(foot(key("update-from-sources"), Tone::Dim));
        return;
    };
    let (state, busy, button) = match &updates.shown {
        State::Quiet | State::Failed(_) => (None, None, Some(("update-check", Does::Check))),
        State::Checking => (None, Some(key("update-checking")), None),
        State::Newest => (Some((key("update-up-to-date"), Tone::Good)), None, Some(("update-check-again", Does::Check))),
        State::Found(found) => (Some((Loc::new("update-available").with("version", found.list.version.to_string()).into(), Tone::Warn)), None, None),
        State::Later(found) => (Some((Loc::new("update-available").with("version", found.list.version.to_string()).into(), Tone::Warn)), None, Some(("update-and-restart", Does::Update))),
        State::Working(version) | State::Restarting(version) => (None, Some(Loc::new("update-updating").with("version", version.to_string()).into()), None),
        State::Ready(version) => (Some((Loc::new("update-downloaded").with("version", version.to_string()).into(), Tone::Good)), None, Some(("update-restart-now", Does::Restart))),
    };
    side.spawn(Node { margin: UiRect::top(Val::Px(8.0)), flex_shrink: 0.0, align_items: AlignItems::FlexStart, ..theme::column(5.0) }).with_children(|column| {
        column.add(foot(Loc::new("update-version").with("version", now.version.to_string()).into(), Tone::Dim));
        column.add(state.map(|(text, tone)| foot(text, tone)));
        if let Some(text) = busy {
            column.spawn(theme::row()).with_children(|row| {
                row.add(Spinner::small(Tone::Dim)).add(foot(text, Tone::Dim));
            });
        }
        column.add(button.map(|(text, does)| Button::small(key(text), does)));
    });
}
