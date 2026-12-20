//! What is pressed: the buttons, a menu's or a list's items, the switch.

use bevy::prelude::*;
use bevy::ui::widget::Button as Pressable;

use crate::press::{Look, Press};
use crate::theme::{ACCENT, CHOSEN, CORNER, QUIET, Tone, round, size};
use crate::words::{Wording, key};
use crate::{Add, Chip, Element, Label, Spacer, Spinner};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Main,
    Quiet,
    Small,
    Bar,
}

/// A button: its words and what it does.
pub struct Button<A> {
    text: Wording,
    act: A,
    kind: Kind,
    tone: Tone,
}

impl<A> Button<A> {
    fn of(text: impl Into<Wording>, act: A, kind: Kind) -> Self {
        Self { text: text.into(), act, kind, tone: Tone::Plain }
    }

    /// The main action of its row: one a row.
    pub fn main(text: impl Into<Wording>, act: A) -> Self {
        Self::of(text, act, Kind::Main)
    }

    /// An action beside the main one.
    pub fn quiet(text: impl Into<Wording>, act: A) -> Self {
        Self::of(text, act, Kind::Quiet)
    }

    /// A small one, where there is little room.
    pub fn small(text: impl Into<Wording>, act: A) -> Self {
        Self::of(text, act, Kind::Small)
    }

    /// One of a toolbar: no background until the cursor is over it. A tone says its state.
    pub fn bar(text: impl Into<Wording>, act: A) -> Self {
        Self::of(text, act, Kind::Bar)
    }

    pub fn tone(self, tone: Tone) -> Self {
        Self { tone, ..self }
    }
}

impl<A: Clone + Send + Sync + 'static> Element for Button<A> {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        let (color, text, x, y) = match self.kind {
            Kind::Main => (ACCENT, size::BUTTON, 12.0, 5.0),
            Kind::Quiet => (QUIET, size::BUTTON, 12.0, 5.0),
            Kind::Small => (QUIET, size::LINE, 8.0, 3.0),
            Kind::Bar => (Color::NONE, size::ROW, 6.0, 2.0),
        };
        let node = Node { padding: UiRect::axes(Val::Px(x), Val::Px(y)), flex_shrink: 0.0, border_radius: round(CORNER), ..default() };
        parent.spawn((Pressable, node, BackgroundColor(color), Look(color), Press(self.act))).with_children(|button| {
            button.add(Label::new(self.text).size(text).tone(self.tone).one_line());
        });
    }
}

/// An item of a menu or a list: a whole row that is pressed, with what it has to say at its
/// right end.
pub struct Item<A> {
    text: Wording,
    act: A,
    chosen: bool,
    busy: bool,
    mark: Option<(Wording, Tone)>,
    tone: Option<Tone>,
    dense: bool,
}

impl<A> Item<A> {
    /// An item of a menu.
    pub fn new(text: impl Into<Wording>, act: A) -> Self {
        Self { text: text.into(), act, chosen: false, busy: false, mark: None, tone: None, dense: false }
    }

    /// A row of a long list: small and close to the next one.
    pub fn dense(text: impl Into<Wording>, act: A) -> Self {
        Self { dense: true, ..Self::new(text, act) }
    }

    pub fn chosen(self, chosen: bool) -> Self {
        Self { chosen, ..self }
    }

    /// Something goes on in it: a spinner turns.
    pub fn busy(self, busy: bool) -> Self {
        Self { busy, ..self }
    }

    /// A word or a number at the right end; nothing for an empty one.
    pub fn mark(self, text: impl Into<Wording>, tone: Tone) -> Self {
        Self { mark: Some((text.into(), tone)).filter(|(text, _)| !text.is_empty()), ..self }
    }

    pub fn tone(self, tone: Tone) -> Self {
        Self { tone: Some(tone), ..self }
    }
}

impl<A: Clone + Send + Sync + 'static> Element for Item<A> {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        let (text, x, y) = if self.dense { (size::ROW, 4.0, 1.0) } else { (size::CARD, 10.0, 6.0) };
        let color = if self.chosen { CHOSEN } else { Color::NONE };
        let tone = self.tone.unwrap_or(if self.chosen || self.dense { Tone::Plain } else { Tone::Dim });
        let node = Node { flex_grow: if self.dense { 1.0 } else { 0.0 }, padding: UiRect::axes(Val::Px(x), Val::Px(y)), column_gap: Val::Px(8.0), align_items: AlignItems::Center, flex_shrink: 0.0, border_radius: round(CORNER), ..default() };
        parent.spawn((Pressable, node, BackgroundColor(color), Look(color), Press(self.act))).with_children(|item| {
            item.add(Label::new(self.text).size(text).tone(tone).one_line());
            if self.busy || self.mark.is_some() {
                item.add(Spacer);
            }
            item.add(self.busy.then(|| Spinner::small(Tone::Plain)));
            item.add(self.mark.map(|(mark, tone)| Label::new(mark).size(size::ROW).tone(tone)));
        });
    }
}

/// A thing that is on or off: its state and the button that changes it.
pub struct Switch<A> {
    on: bool,
    act: A,
}

impl<A> Switch<A> {
    pub fn new(on: bool, act: A) -> Self {
        Self { on, act }
    }
}

impl<A: Clone + Send + Sync + 'static> Element for Switch<A> {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        parent.add(if self.on { Chip::new(key("kit-on"), Tone::Good) } else { Chip::new(key("kit-off"), Tone::Dim) });
        parent.add(Button::quiet(key(if self.on { "kit-turn-off" } else { "kit-turn-on" }), self.act));
    }
}
