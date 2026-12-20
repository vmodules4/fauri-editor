//! What the hub's and the editor's windows are made of. One theme ([`theme`]) and a few ready
//! elements; a page says *what* it shows (a card, its chip, its button) and never how it looks:
//! colours, sizes and corners are here only, so a change of them is a change of both programs.
//!
//! An element is a value built by its own short interface and added to a parent:
//!
//! ```ignore
//! page.add(Card::new("Rust").line("1.4 GB on the disk").end(Button::main("Install", Does::Install)));
//! page.add(Card::new("Installing Rust").busy().task("job:7"));
//! ```
//!
//! * words: [`Title`], [`Heading`], [`Note`], [`Label`];
//! * [`Button`]: the main action of a row, the actions beside it, the small one; [`Item`]: a
//!   row of a menu or a list; [`Switch`]: a thing that is on or off. All of them carry what
//!   they do as a value of the program's own type `A`; a press is the message [`Pressed<A>`];
//! * [`Chip`]: a state in a word; [`Spinner`]: something goes on;
//! * [`Card`]: a thing with its line, what can be done with it at its right end, and - while
//!   it takes time - its bar;
//! * [`ProgressBar`]: how far a task is ([`Tasks`]), the same bar for a download, an unpacking,
//!   a build, an update. The page is built once; the numbers come to the bar by themselves;
//! * [`Field`]: the box the keyboard types into; what is typed is in [`Fields`].
//!
//! [`Kit<A>`] adds the systems behind them and the font (Noto Sans: Latin, Cyrillic, Greek). [`words`]:
//! the tools' own texts by key, in the language picked. [`drive`]: a window operated by a script (testing).

mod button;
mod card;
mod chip;
pub mod drive;
mod field;
mod press;
mod progress;
mod scroll;
mod text;
pub mod theme;
pub mod words;

use std::marker::PhantomData;

use bevy::prelude::*;

pub use button::{Button, Item, Switch};
pub use card::Card;
pub use chip::{Chip, Spinner};
pub use field::{Accepts, Field, Fields, Typed};
pub use press::{Look, Press, Pressed};
pub use progress::{Progress, ProgressBar, Tasks};
pub use scroll::Scrolls;
pub use text::{Heading, Label, Note, Title};
pub use theme::Tone;
pub use words::{Keyed, Lang, Loc, Wording, key, tr};

/// Something a page is made of.
pub trait Element {
    fn build(self, parent: &mut ChildSpawnerCommands);
}

/// Nothing, when there is nothing to show.
impl<E: Element> Element for Option<E> {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        if let Some(element) = self {
            element.build(parent);
        }
    }
}

/// Adding elements to a node.
pub trait Add {
    fn add(&mut self, element: impl Element) -> &mut Self;
}

impl Add for ChildSpawnerCommands<'_> {
    fn add(&mut self, element: impl Element) -> &mut Self {
        element.build(self);
        self
    }
}

/// What takes the room between two ends of a row or a column.
pub struct Spacer;

impl Element for Spacer {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        parent.spawn(Node { flex_grow: 1.0, min_height: Val::Px(0.0), ..default() });
    }
}

/// The systems behind the elements, for buttons that do `A`.
pub struct Kit<A>(PhantomData<A>);

impl<A> Default for Kit<A> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

/// When the presses and the typed text are read: what acts on them runs after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Heard;

impl<A: Clone + Send + Sync + 'static> Plugin for Kit<A> {
    fn build(&self, app: &mut App) {
        // A font with Latin and Cyrillic in place of Bevy's own (Latin only): every text that
        // names no font is drawn with it.
        let font = Font::from_bytes(theme::panel_font().to_vec());
        let _ = app.world_mut().resource_mut::<Assets<Font>>().insert(AssetId::default(), font);
        app.add_message::<Pressed<A>>()
            .add_message::<Typed>()
            .init_resource::<Tasks>()
            .init_resource::<Fields>()
            .add_systems(Update, (press::press::<A>, field::keys, field::focus).in_set(Heard))
            .add_systems(Update, (press::hover, chip::spin, progress::animate, field::show, scroll::scroll));
    }
}
