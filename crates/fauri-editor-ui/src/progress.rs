//! Progress: one bar for everything that takes time.
//!
//! What goes on is said to [`Tasks`] under a key, as often as it is known; a [`ProgressBar`]
//! of that key shows it - on a card, in a status line, in as many places as it stands. The
//! bar glides between the numbers and remembers where it was when its page is built again; a
//! light runs along it, so a long step does not look like a stopped one; with no number known
//! a piece of the bar goes to and fro. The line under it says what is being done, and at its
//! end how far it is and for how long.

use std::collections::HashMap;
use std::time::Instant;

use bevy::prelude::*;

use crate::theme::{ACCENT, FIELD, GAP, column, round};
use crate::{Element, Label};

/// How far something is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Progress {
    /// What is being done now.
    pub line: String,
    /// The part done, 0 to 1; none when it is not known.
    pub part: Option<f32>,
}

impl Progress {
    pub fn new(line: impl Into<String>, part: Option<f32>) -> Self {
        Self { line: line.into(), part: part.map(|part| part.clamp(0.0, 1.0)) }
    }
}

#[derive(Clone)]
struct Task {
    now: Progress,
    /// Where the bar is drawn: on its way to `now.part`.
    shown: f32,
    since: Instant,
}

/// Everything that goes on, by its key.
#[derive(Resource, Default)]
pub struct Tasks(HashMap<String, Task>);

impl Tasks {
    /// The task is this far. Its first word starts its clock.
    pub fn set(&mut self, key: &str, now: Progress) {
        match self.0.get_mut(key) {
            Some(task) => task.now = now,
            None => drop(self.0.insert(key.to_owned(), Task { shown: 0.0, since: Instant::now(), now })),
        }
    }

    /// `to` is the same task as `from`, with its clock: one shown in a second place whose bar
    /// is not built again when the task changes. With no `from`, `to` ends.
    pub fn mirror(&mut self, from: Option<&str>, to: &str) {
        match from.and_then(|from| self.0.get(from)).cloned() {
            Some(task) => drop(self.0.insert(to.to_owned(), task)),
            None => self.end(to),
        }
    }

    pub fn end(&mut self, key: &str) {
        self.0.remove(key);
    }

    /// Ends the tasks whose key `stays` refuses.
    pub fn keep(&mut self, stays: impl Fn(&str) -> bool) {
        self.0.retain(|key, _| stays(key));
    }
}

/// `1:05`, `1:02:03`.
fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// `42%   1:05`.
fn figures(task: &Task) -> String {
    let time = clock(task.since.elapsed().as_secs());
    task.now.part.map_or_else(|| time.clone(), |part| format!("{}%   {time}", (part * 100.0).floor()))
}

/// The bar of a task.
pub struct ProgressBar {
    key: String,
    thin: bool,
}

impl ProgressBar {
    /// The whole bar: the track over its line and its figures.
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), thin: false }
    }

    /// The track and the figures in a row, for a status line or a toolbar that has the words
    /// beside it.
    pub fn thin(key: impl Into<String>) -> Self {
        Self { key: key.into(), thin: true }
    }
}

/// The parts of a bar, with their task's key.
#[derive(Component)]
pub(crate) struct Fill(String);
#[derive(Component)]
pub(crate) struct Light(String);
#[derive(Component)]
pub(crate) enum Words {
    Line(String),
    Figures(String),
}

/// How wide the piece that goes to and fro is, and the light, in percent.
const PIECE: f32 = 26.0;
const LIGHT: f32 = 34.0;

fn track(parent: &mut ChildSpawnerCommands, key: &str, node: Node) {
    let node = Node { height: Val::Px(6.0), border_radius: round(3.0), overflow: Overflow::clip(), flex_shrink: 0.0, ..node };
    parent.spawn((node, BackgroundColor(FIELD))).with_children(|track| {
        let part = |width: f32| Node { position_type: PositionType::Absolute, width: Val::Percent(width), height: Val::Percent(100.0), border_radius: round(3.0), overflow: Overflow::clip(), ..default() };
        track.spawn((Fill(key.to_owned()), part(0.0), BackgroundColor(ACCENT))).with_children(|fill| {
            let (clear, bright) = (Color::srgba(1.0, 1.0, 1.0, 0.0), Color::srgba(1.0, 1.0, 1.0, 0.35));
            let soft = LinearGradient::to_right(vec![clear.into(), bright.into(), clear.into()]);
            fill.spawn((Light(key.to_owned()), part(LIGHT), BackgroundGradient::from(soft)));
        });
    });
}

impl Element for ProgressBar {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        let words = |text: Words| (text, Label::new("").dim().one_line().bundle());
        let figures = Node { flex_shrink: 0.0, ..default() };
        if self.thin {
            parent.spawn(Node { column_gap: Val::Px(GAP), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|row| {
                track(row, &self.key, Node { width: Val::Px(160.0), ..default() });
                row.spawn((figures, words(Words::Figures(self.key))));
            });
            return;
        }
        parent.spawn(Node { flex_shrink: 0.0, ..column(5.0) }).with_children(|bar| {
            track(bar, &self.key, default());
            bar.spawn(Node { column_gap: Val::Px(GAP), ..default() }).with_children(|row| {
                row.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: Val::Px(0.0), min_width: Val::Px(0.0), overflow: Overflow::clip_x(), ..default() }).with_child(words(Words::Line(self.key.clone())));
                row.spawn((figures, words(Words::Figures(self.key))));
            });
        });
    }
}

/// Where a thing that goes to and fro is, 0 to 1, slow at the ends.
fn sway(seconds: f32) -> f32 {
    0.5 - 0.5 * (seconds * 1.9).cos()
}

pub(crate) fn animate(
    time: Res<Time>,
    mut tasks: ResMut<Tasks>,
    mut fills: Query<(&Fill, &mut Node), Without<Light>>,
    mut lights: Query<(&Light, &mut Node), Without<Fill>>,
    mut words: Query<(&Words, &mut Text)>,
) {
    // A tenth of a second to cover most of a step: the bar glides, it does not jump.
    let near = 1.0 - (-time.delta_secs() * 9.0).exp();
    for task in tasks.0.values_mut() {
        task.shown += (task.now.part.unwrap_or(0.0) - task.shown) * near;
    }
    let seconds = time.elapsed_secs();
    for (fill, mut node) in &mut fills {
        let Some(task) = tasks.0.get(&fill.0) else { continue };
        (node.left, node.width) = match task.now.part {
            Some(_) => (Val::Percent(0.0), Val::Percent(task.shown * 100.0)),
            None => (Val::Percent(sway(seconds) * (100.0 - PIECE)), Val::Percent(PIECE)),
        };
    }
    for (light, mut node) in &mut lights {
        let known = tasks.0.get(&light.0).is_some_and(|task| task.now.part.is_some());
        // Along the filled part in a second and a half, then a rest.
        let at = if known { (seconds % 2.2) / 1.5 } else { 2.0 };
        node.left = Val::Percent(at * (100.0 + LIGHT) - LIGHT);
    }
    for (words, mut text) in &mut words {
        let (key, figured) = match words {
            Words::Line(key) => (key, false),
            Words::Figures(key) => (key, true),
        };
        let Some(task) = tasks.0.get(key) else { continue };
        let now = if figured { figures(task) } else { task.now.line.clone() };
        if text.0 != now {
            text.0 = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_is_read_at_a_glance() {
        assert_eq!((clock(5), clock(65), clock(3723)), ("0:05".to_owned(), "1:05".to_owned(), "1:02:03".to_owned()));
    }

    #[test]
    fn a_task_keeps_its_place_when_it_goes_on() {
        let mut tasks = Tasks::default();
        tasks.set("a", Progress::new("one", Some(0.5)));
        tasks.0.get_mut("a").unwrap().shown = 0.4;
        tasks.set("a", Progress::new("two", Some(7.0)));
        let task = &tasks.0["a"];
        assert_eq!((task.shown, task.now.part, task.now.line.as_str()), (0.4, Some(1.0), "two"));
        tasks.keep(|key| key != "a");
        assert!(tasks.0.is_empty());
    }
}
