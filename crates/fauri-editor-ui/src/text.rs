//! Words.

use bevy::prelude::*;
use bevy::text::{LineBreak, TextLayout};

use crate::theme::{Tone, column, size};
use crate::words::{Keyed, Wording};
use crate::{Add, Element};

/// Words of a size and a tone, for what no other element says.
pub struct Label {
    text: Wording,
    upper: bool,
    size: f32,
    tone: Tone,
    one_line: bool,
    margin: UiRect,
}

impl Label {
    pub fn new(text: impl Into<Wording>) -> Self {
        Self { text: text.into(), upper: false, size: size::LINE, tone: Tone::Plain, one_line: false, margin: UiRect::ZERO }
    }

    pub fn size(self, size: f32) -> Self {
        Self { size, ..self }
    }

    pub fn tone(self, tone: Tone) -> Self {
        Self { tone, ..self }
    }

    pub fn dim(self) -> Self {
        self.tone(Tone::Dim)
    }

    /// Never broken into lines: the parent cuts what does not fit.
    pub fn one_line(self) -> Self {
        Self { one_line: true, ..self }
    }

    pub fn margin(self, margin: UiRect) -> Self {
        Self { margin, ..self }
    }

    /// In capitals, by the language's own rules.
    pub fn upper(self) -> Self {
        Self { upper: true, ..self }
    }

    /// The label as components, for a node that keeps more of its own beside it.
    pub fn bundle(self) -> impl Bundle {
        let layout = TextLayout { linebreak: if self.one_line { LineBreak::NoWrap } else { LineBreak::WordOrCharacter }, ..default() };
        let words = if self.upper { self.text.text().to_uppercase() } else { self.text.text() };
        let keyed = Keyed(self.text.key().unwrap_or_default().to_owned());
        (Text::new(words), keyed, TextFont { font_size: FontSize::Px(self.size), ..default() }, TextColor(self.tone.color()), layout)
    }
}

impl Element for Label {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        let node = Node { margin: self.margin, ..default() };
        parent.spawn((node, self.bundle()));
    }
}

/// A page's name and the line that says what it is for.
pub struct Title {
    text: Wording,
    line: Wording,
}

impl Title {
    pub fn new(text: impl Into<Wording>, line: impl Into<Wording>) -> Self {
        Self { text: text.into(), line: line.into() }
    }
}

impl Element for Title {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        parent.spawn(Node { flex_shrink: 1.0, ..column(2.0) }).with_children(|words| {
            words.add(Label::new(self.text).size(size::TITLE)).add(Label::new(self.line).dim());
        });
    }
}

/// The name of a group of cards.
pub struct Heading(Wording);

impl Heading {
    pub fn new(text: impl Into<Wording>) -> Self {
        Self(text.into())
    }
}

impl Element for Heading {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        parent.spawn((Node { margin: UiRect::top(Val::Px(8.0)), flex_shrink: 0.0, ..default() }, Label::new(self.0).upper().dim().bundle()));
    }
}

/// A line of plain words among the cards.
pub struct Note {
    text: Wording,
    tone: Tone,
}

impl Note {
    pub fn new(text: impl Into<Wording>) -> Self {
        Self { text: text.into(), tone: Tone::Dim }
    }

    pub fn tone(self, tone: Tone) -> Self {
        Self { tone, ..self }
    }
}

impl Element for Note {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        parent.spawn((Node { flex_shrink: 0.0, ..default() }, Label::new(self.text).size(size::ROW).tone(self.tone).bundle()));
    }
}
