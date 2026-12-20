//! The colours and the sizes, named by what they are for.

use bevy::prelude::*;

/// Behind everything.
pub const BACKGROUND: Color = Color::srgb(0.11, 0.11, 0.13);
/// A sidebar, a toolbar, a panel's head: darker than the page.
pub const SIDE: Color = Color::srgb(0.085, 0.085, 0.1);
/// A card on the page.
pub const CARD: Color = Color::srgb(0.16, 0.16, 0.19);
/// What is filled in: a text field, a bar's track.
pub const FIELD: Color = Color::srgb(0.065, 0.065, 0.08);
/// The main action, a bar's filled part, an edge that asks for a look.
pub const ACCENT: Color = Color::srgb(0.24, 0.44, 0.74);
/// Every other button.
pub const QUIET: Color = Color::srgb(0.24, 0.24, 0.29);
/// The open section, the selected row.
pub const CHOSEN: Color = Color::srgb(0.17, 0.25, 0.39);
const TEXT: Color = Color::srgb(0.9, 0.9, 0.92);
const DIM: Color = Color::srgb(0.58, 0.59, 0.64);
const BRIGHT: Color = Color::srgb(0.52, 0.72, 1.0);
const GOOD: Color = Color::srgb(0.45, 0.8, 0.55);
const WARN: Color = Color::srgb(0.95, 0.75, 0.35);
const BAD: Color = Color::srgb(0.95, 0.5, 0.42);

/// What a word, a chip or an edge means; its colour follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Plain,
    /// Beside the point.
    Dim,
    /// Switched on, going on, offered.
    Accent,
    Good,
    Warn,
    Bad,
}

impl Tone {
    pub fn color(self) -> Color {
        match self {
            Tone::Plain => TEXT,
            Tone::Dim => DIM,
            Tone::Accent => BRIGHT,
            Tone::Good => GOOD,
            Tone::Warn => WARN,
            Tone::Bad => BAD,
        }
    }
}

/// The sizes of the words.
pub mod size {
    pub const TITLE: f32 = 22.0;
    pub const NAME: f32 = 18.0;
    /// A card's name, a menu's item.
    pub const CARD: f32 = 15.0;
    pub const BUTTON: f32 = 14.0;
    /// The rows of the editor's lists.
    pub const ROW: f32 = 13.0;
    /// A line under a name, a chip.
    pub const LINE: f32 = 12.0;
    pub const FOOT: f32 = 11.0;
}

/// The corners of what is pressed and typed into, and of what holds it.
pub const CORNER: f32 = 4.0;
pub const CARD_CORNER: f32 = 6.0;
/// The room between things in a row.
pub const GAP: f32 = 8.0;

pub(crate) fn round(radius: f32) -> BorderRadius {
    BorderRadius::all(Val::Px(radius))
}

/// Things side by side, in the middle of the row's height.
pub fn row() -> Node {
    Node { column_gap: Val::Px(GAP), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }
}

/// Things under each other.
pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(gap), ..default() }
}

/// The font of the panels, built in: the engine's Noto Sans (Latin, Cyrillic, Greek). The one
/// place to change it.
pub fn panel_font() -> &'static [u8] {
    fauri_fonts::NOTO_SANS_REGULAR
}
