//! The card: a thing with its line and what can be done with it.

use bevy::prelude::*;

use crate::theme::{CARD, CARD_CORNER, GAP, Tone, column, round, size};
use crate::{Add, Element, Label, ProgressBar, Spinner};

/// What an element of a card's right end adds.
type End<'a> = Box<dyn FnOnce(&mut ChildSpawnerCommands) + 'a>;

/// A thing: its name, a dim line under it, at its right end the states and the buttons; an
/// edge when it asks for a look; a bar while it takes time.
pub struct Card<'a> {
    name: crate::Wording,
    line: crate::Wording,
    edge: Option<Tone>,
    busy: bool,
    task: Option<String>,
    ends: Vec<End<'a>>,
}

/// The name of the card an element is in (`drive` finds a button by it).
#[derive(Component)]
pub(crate) struct Named(pub String);

impl<'a> Card<'a> {
    pub fn new(name: impl Into<crate::Wording>) -> Self {
        Self { name: name.into(), line: String::new().into(), edge: None, busy: false, task: None, ends: Vec::new() }
    }

    /// The dim line under the name.
    pub fn line(self, line: impl Into<crate::Wording>) -> Self {
        Self { line: line.into(), ..self }
    }

    /// A coloured edge: news, a problem.
    pub fn edge(self, tone: Tone) -> Self {
        Self { edge: Some(tone), ..self }
    }

    /// Something goes on with it: a spinner.
    pub fn busy(self) -> Self {
        Self { busy: true, ..self.edge(Tone::Accent) }
    }

    /// Something goes on with it that says how far it is: the bar of that task (`Tasks`).
    pub fn task(self, key: impl Into<String>) -> Self {
        Self { task: Some(key.into()), ..self.edge(Tone::Accent) }
    }

    /// The next thing at the right end.
    pub fn end(mut self, element: impl Element + 'a) -> Self {
        self.ends.push(Box::new(move |row| element.build(row)));
        self
    }
}

impl Element for Card<'_> {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        let edge = self.edge.map_or(CARD, |tone| tone.color().with_alpha(0.6));
        let node = Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)), flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), border_radius: round(CARD_CORNER), ..column(7.0) };
        parent.spawn((node, BackgroundColor(CARD), BorderColor::all(edge), Named(self.name.text()))).with_children(|card| {
            card.spawn(Node { column_gap: Val::Px(GAP), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                row.add(self.busy.then(Spinner::new));
                row.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, min_width: Val::Px(0.0), overflow: Overflow::clip_x(), ..column(2.0) }).with_children(|words| {
                    words.add(Label::new(self.name).size(size::CARD));
                    words.add((!self.line.is_empty()).then(|| Label::new(self.line).dim()));
                });
                for end in self.ends {
                    end(row);
                }
            });
            card.add(self.task.map(ProgressBar::new));
        });
    }
}
