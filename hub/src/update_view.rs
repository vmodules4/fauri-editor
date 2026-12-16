//! How a newer hub shows (`updates`): a banner over the page - what was found with its
//! buttons, the download with its bar, the restart - and a line at the foot of the sidebar
//! with this hub's version, where a look for a newer one is asked for.

use bevy::prelude::*;
use fauri_session::update;

use crate::Does;
use crate::ui::{ACCENT, BAD, CARD, DIM, FIELD, GOOD, QUIET, TEXT, WARN, Look, button, label, quiet, spacer, spinner};
use crate::updates::{State, Updates};

/// The filled part of the download's bar: how full it shows now.
#[derive(Component)]
pub struct Bar(f32);

/// The line under the bar.
#[derive(Component)]
pub struct BarLine;

fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1024 * 1024)
}

/// What the download's line says.
fn line(state: &State) -> String {
    match state {
        State::Working { piece, done, of, .. } if piece.is_empty() || *of == 0 => format!("Starting... {} MB to download", megabytes(*of)),
        State::Working { piece, done, of, .. } => format!("Downloading {piece}: {} of {} MB  ({}%)", megabytes(*done), megabytes(*of), done * 100 / of),
        State::Placing(_) => "Putting the new files in place...".to_owned(),
        _ => String::new(),
    }
}

/// How full the bar is, 0 to 1.
fn part(state: &State) -> f32 {
    match state {
        State::Working { done, of, .. } if *of > 0 => *done as f32 / *of as f32,
        State::Placing(_) => 1.0,
        _ => 0.0,
    }
}

/// A banner: a card with a coloured edge, its text on the left and what `more` adds on the right.
fn banner(list: &mut ChildSpawnerCommands, edge: Color, title: String, text: String, more: impl FnOnce(&mut ChildSpawnerCommands), below: impl FnOnce(&mut ChildSpawnerCommands)) {
    let node = Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)), row_gap: Val::Px(8.0), flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), border_radius: BorderRadius::all(Val::Px(5.0)), ..default() };
    list.spawn((node, BackgroundColor(CARD), BorderColor::all(edge))).with_children(|card| {
        card.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
            row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), flex_shrink: 1.0, ..default() }).with_children(|words| {
                words.spawn(label(title, 15.0, TEXT));
                if !text.is_empty() {
                    words.spawn(label(text, 12.0, DIM));
                }
            });
            spacer(row);
            more(row);
        });
        below(card);
    });
}

/// The banner over a page's body, when there is something to say.
pub fn fill(list: &mut ChildSpawnerCommands, updates: &Updates) {
    let nothing = |_: &mut ChildSpawnerCommands| {};
    match &updates.shown {
        State::Quiet | State::Checking | State::Newest | State::Later(_) => {}
        State::Found(found) => {
            let pieces: Vec<&str> = found.changed.iter().map(|piece| piece.name.as_str()).collect();
            let now = update::installed().map_or_else(String::new, |list| format!("You have {}. ", list.version));
            let text = format!("{now}{} MB to download: only what changed ({}). Projects and settings stay as they are.", found.megabytes(), pieces.join(", "));
            let buttons = |row: &mut ChildSpawnerCommands| {
                quiet(row, "What's new", Does::Notes);
                quiet(row, "Later", Does::Later);
                button(row, "Update and restart", Does::Update);
            };
            banner(list, ACCENT, format!("Fauri Hub {} is available", found.list.version), text, buttons, nothing);
        }
        State::Working { version, .. } | State::Placing(version) => {
            let bar = |card: &mut ChildSpawnerCommands| {
                card.spawn((Node { height: Val::Px(6.0), border_radius: BorderRadius::all(Val::Px(3.0)), overflow: Overflow::clip(), ..default() }, BackgroundColor(FIELD))).with_children(|track| {
                    let filled = part(&updates.shown);
                    track.spawn((Bar(filled), Node { width: Val::Percent(filled * 100.0), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(3.0)), ..default() }, BackgroundColor(ACCENT)));
                });
                card.spawn((BarLine, label(line(&updates.shown), 12.0, DIM)));
            };
            banner(list, ACCENT, format!("Updating to {version}"), "You can keep working while it downloads.".to_owned(), |row| spinner(row, 20.0, TEXT), bar);
        }
        State::Restarting(version) => banner(list, GOOD, format!("{version} is in place"), "Starting the hub again... (after the job that is running, if one is)".to_owned(), |row| spinner(row, 20.0, GOOD), nothing),
        State::Ready(version) => {
            let buttons = |row: &mut ChildSpawnerCommands| {
                quiet(row, "Later", Does::Later);
                button(row, "Restart now", Does::Restart);
            };
            banner(list, GOOD, format!("Fauri Hub {version} is downloaded"), "It starts with the next launch. An open editor starts again by itself.".to_owned(), buttons, nothing);
        }
        State::Failed(why) => {
            let buttons = |row: &mut ChildSpawnerCommands| {
                quiet(row, "Dismiss", Does::Later);
                button(row, "Try again", Does::Check);
            };
            banner(list, BAD, "The update did not work".to_owned(), format!("{why} Nothing was changed."), buttons, nothing);
        }
    }
}

/// A small button of the sidebar's foot.
fn small(row: &mut ChildSpawnerCommands, text: &str, does: Does) {
    let node = Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), flex_shrink: 0.0, border_radius: BorderRadius::all(Val::Px(3.0)), ..default() };
    row.spawn((Button, node, BackgroundColor(QUIET), Look(QUIET), does)).with_child(label(text, 12.0, TEXT));
}

/// The foot of the sidebar: this hub's version and what is known of a newer one.
pub fn foot(side: &mut ChildSpawnerCommands, updates: &Updates) {
    let Some(now) = update::installed() else {
        side.spawn(label("Built from the sources", 11.0, DIM));
        return;
    };
    let column = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), margin: UiRect::top(Val::Px(8.0)), flex_shrink: 0.0, ..default() };
    side.spawn(column).with_children(|foot| {
        let row = || Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() };
        match &updates.shown {
            State::Quiet | State::Failed(_) => {
                foot.spawn(label(format!("Fauri Hub {}", now.version), 11.0, DIM));
                foot.spawn(row()).with_children(|row| small(row, "Check for updates", Does::Check));
            }
            State::Checking => drop(foot.spawn(row()).with_children(|row| {
                spinner(row, 11.0, DIM);
                row.spawn(label("Checking for updates...", 11.0, DIM));
            })),
            State::Newest => {
                foot.spawn(label(format!("Fauri Hub {}", now.version), 11.0, DIM));
                foot.spawn(label("Up to date", 11.0, GOOD));
            }
            State::Found(found) | State::Later(found) => {
                foot.spawn(label(format!("Fauri Hub {}", now.version), 11.0, DIM));
                foot.spawn(label(format!("{} is available", found.list.version), 11.0, WARN));
                if matches!(updates.shown, State::Later(_)) {
                    foot.spawn(row()).with_children(|row| small(row, "Update and restart", Does::Update));
                }
            }
            State::Working { version, .. } | State::Placing(version) | State::Restarting(version) => drop(foot.spawn(row()).with_children(|row| {
                spinner(row, 11.0, DIM);
                row.spawn(label(format!("Updating to {version}"), 11.0, DIM));
            })),
            State::Ready(version) => {
                foot.spawn(label(format!("{version} is downloaded"), 11.0, GOOD));
                foot.spawn(row()).with_children(|row| small(row, "Restart now", Does::Restart));
            }
        }
    });
}

/// The bar fills evenly towards where the download is, and its line follows the numbers.
pub fn animate(time: Res<Time>, updates: Res<Updates>, mut bars: Query<(&mut Bar, &mut Node)>, mut lines: Query<&mut Text, With<BarLine>>) {
    let aim = part(&updates.shown);
    for (mut bar, mut node) in &mut bars {
        // A tenth of a second to cover most of a step: the bar glides, it does not jump.
        let near = 1.0 - (-time.delta_secs() * 9.0).exp();
        bar.0 += (aim - bar.0) * near;
        node.width = Val::Percent(bar.0.clamp(0.0, 1.0) * 100.0);
    }
    let text = line(&updates.shown);
    for mut shown in &mut lines {
        if shown.0 != text && !text.is_empty() {
            shown.0.clone_from(&text);
        }
    }
}
