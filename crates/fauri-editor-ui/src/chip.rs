//! States: the chip (in a word) and the spinner (something goes on).

use bevy::prelude::*;

use crate::theme::{Tone, round, size};
use crate::{Add, Element, Label};

/// A state in a word or two, in its colour; a busy one turns a spinner.
pub struct Chip {
    text: crate::Wording,
    tone: Tone,
    busy: bool,
}

impl Chip {
    pub fn new(text: impl Into<crate::Wording>, tone: Tone) -> Self {
        Self { text: text.into(), tone, busy: false }
    }

    /// A state that is a process.
    pub fn busy(text: impl Into<crate::Wording>) -> Self {
        Self { text: text.into(), tone: Tone::Accent, busy: true }
    }
}

impl Element for Chip {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        let node = Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), column_gap: Val::Px(6.0), align_items: AlignItems::Center, flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), border_radius: round(10.0), ..default() };
        parent.spawn((node, BorderColor::all(self.tone.color().with_alpha(0.55)))).with_children(|chip| {
            chip.add(self.busy.then(|| Spinner::small(self.tone)));
            chip.add(Label::new(self.text).size(size::LINE).tone(self.tone).one_line());
        });
    }
}

/// A dot of a spinner: which one of the ring.
#[derive(Component)]
pub(crate) struct Dot(u8);

const DOTS: u8 = 8;

/// The turning ring of dots: something goes on, so that waiting does not look like nothing
/// happening.
pub struct Spinner {
    size: f32,
    tone: Tone,
}

impl Spinner {
    /// Beside a card's words.
    pub fn new() -> Self {
        Self { size: 20.0, tone: Tone::Plain }
    }

    /// In a line of text.
    pub fn small(tone: Tone) -> Self {
        Self { size: 12.0, tone }
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl Element for Spinner {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        let Self { size, tone } = self;
        let dot = size * 0.2;
        parent.spawn(Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() }).with_children(|ring| {
            for index in 0..DOTS {
                let angle = std::f32::consts::TAU * f32::from(index) / f32::from(DOTS);
                let (x, y) = ((size - dot) * 0.5 * (1.0 + angle.sin()), (size - dot) * 0.5 * (1.0 - angle.cos()));
                let node = Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(y), width: Val::Px(dot), height: Val::Px(dot), border_radius: BorderRadius::all(Val::Percent(50.0)), ..default() };
                ring.spawn((node, BackgroundColor(tone.color()), Dot(index)));
            }
        });
    }
}

/// The ring turns: the brightest dot goes round once a second, the others fade behind it.
pub(crate) fn spin(time: Res<Time>, mut dots: Query<(&Dot, &mut BackgroundColor)>) {
    let head = time.elapsed_secs().fract() * f32::from(DOTS);
    for (dot, mut color) in &mut dots {
        let behind = (head - f32::from(dot.0)).rem_euclid(f32::from(DOTS)) / f32::from(DOTS);
        color.0.set_alpha(0.15 + 0.85 * (1.0 - behind).powi(2));
    }
}
