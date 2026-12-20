//! The box the keyboard types into. What is typed is kept in [`Fields`] under the field's
//! name, so a page built again loses nothing; each change is the message [`Typed`].

use std::collections::HashMap;

use bevy::clipboard::{Clipboard, ClipboardRead};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::ui::widget::Button as Pressable;

use crate::press::Look;
use crate::theme::{ACCENT, CORNER, FIELD, QUIET, Tone, round, size};
use crate::{Element, Label};

/// What a field takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accepts {
    /// A file's name: small letters, digits and `_`; the rest is turned into those or left out.
    Name,
    /// Anything of one line.
    Line,
}

impl Accepts {
    /// What of `text` gets into the field.
    fn filter(self, text: &str) -> String {
        let name = |c: char| match c {
            'a'..='z' | '0'..='9' | '_' => Some(c),
            'A'..='Z' => Some(c.to_ascii_lowercase()),
            '-' | ' ' => Some('_'),
            _ => None,
        };
        match self {
            Accepts::Name => text.chars().filter_map(name).collect(),
            Accepts::Line => text.chars().filter(|c| !c.is_control()).collect(),
        }
    }

    fn most(self) -> usize {
        match self {
            Accepts::Name => 48,
            Accepts::Line => 400,
        }
    }
}

/// A field of that name; only one on a page has the keyboard: the first, or the one clicked.
pub struct Field {
    name: &'static str,
    hint: String,
    accepts: Accepts,
    width: f32,
}

impl Field {
    pub fn new(name: &'static str, hint: impl Into<crate::Wording>, accepts: Accepts) -> Self {
        Self { name, hint: hint.into().text(), accepts, width: 260.0 }
    }

    pub fn width(self, width: f32) -> Self {
        Self { width, ..self }
    }
}

#[derive(Component)]
pub(crate) struct Shows {
    name: &'static str,
    hint: String,
    accepts: Accepts,
    /// How many letters there is room for.
    fits: usize,
}

/// A letter's width on average (Noto Sans is not monospace: a guess that errs on the wide side).
const LETTER: f32 = size::BUTTON * 0.58;

/// The end of `text` that has room: what is typed now is what is seen.
fn tail(text: &str, fits: usize) -> String {
    let count = text.chars().count();
    if count <= fits { text.to_owned() } else { format!("...{}", text.chars().skip(count + 4 - fits).collect::<String>()) }
}

#[derive(Component)]
pub(crate) struct Inside(&'static str);

impl Element for Field {
    fn build(self, parent: &mut ChildSpawnerCommands) {
        let node = Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)), width: Val::Px(self.width), min_height: Val::Px(28.0), flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), border_radius: round(CORNER), overflow: Overflow::clip_x(), ..default() };
        let fits = ((self.width - 24.0) / LETTER) as usize;
        let shows = Shows { name: self.name, hint: self.hint, accepts: self.accepts, fits };
        parent.spawn((Pressable, node, BackgroundColor(FIELD), Look(FIELD), BorderColor::all(QUIET), shows)).with_child((Inside(self.name), Label::new("").size(size::BUTTON).one_line().bundle()));
    }
}

/// What is typed, by the fields' names.
#[derive(Resource, Default)]
pub struct Fields {
    texts: HashMap<&'static str, String>,
    focus: Option<&'static str>,
    paste: Option<ClipboardRead>,
}

impl Fields {
    pub fn text(&self, name: &str) -> &str {
        self.texts.get(name).map_or("", String::as_str)
    }

    pub fn clear(&mut self, name: &str) {
        self.texts.remove(name);
    }
}

/// A field's text changed, or (`entered`) Enter was pressed in it.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct Typed {
    pub field: &'static str,
    pub entered: bool,
}

/// A click gives a field the keyboard.
pub(crate) fn focus(clicked: Query<(&Interaction, &Shows), Changed<Interaction>>, mut fields: ResMut<Fields>) {
    for (interaction, shows) in &clicked {
        if *interaction == Interaction::Pressed {
            fields.focus = Some(shows.name);
        }
    }
}

pub(crate) fn keys(mut keys: MessageReader<KeyboardInput>, held: Res<ButtonInput<KeyCode>>, shown: Query<&Shows>, mut clipboard: ResMut<Clipboard>, mut fields: ResMut<Fields>, mut typed: MessageWriter<Typed>) {
    let Some(field) = shown.iter().find(|shows| Some(shows.name) == fields.focus).or(shown.iter().next()) else {
        keys.clear();
        return;
    };
    if fields.focus != Some(field.name) {
        fields.focus = Some(field.name);
    }
    let command = held.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    let mut text = fields.text(field.name).to_owned();
    let mut entered = false;
    for key in keys.read().filter(|key| key.state == ButtonState::Pressed) {
        match &key.logical_key {
            Key::Enter => entered = !text.is_empty(),
            Key::Escape => text.clear(),
            Key::Backspace if command => text.clear(),
            Key::Backspace => drop(text.pop()),
            Key::Space => text.push_str(&field.accepts.filter(" ")),
            Key::Character(letters) if command => {
                if letters.eq_ignore_ascii_case("v") {
                    fields.paste = Some(clipboard.fetch_text());
                }
            }
            Key::Character(letters) => text.push_str(&field.accepts.filter(letters)),
            _ => {}
        }
    }
    if let Some(read) = &mut fields.paste
        && let Some(pasted) = read.poll_result()
    {
        text.push_str(&field.accepts.filter(pasted.unwrap_or_default().trim()));
        fields.paste = None;
    }
    text = text.chars().take(field.accepts.most()).collect();
    if text != fields.text(field.name) {
        fields.texts.insert(field.name, text);
        typed.write(Typed { field: field.name, entered: false });
    }
    if entered {
        typed.write(Typed { field: field.name, entered: true });
    }
}

/// The text with its caret, else what to type; the edge of the one with the keyboard is lit.
pub(crate) fn show(time: Res<Time>, fields: Res<Fields>, mut boxes: Query<(&Shows, &mut BorderColor)>, mut insides: Query<(&Inside, &mut Text, &mut TextColor)>) {
    for (shows, mut border) in &mut boxes {
        let focused = fields.focus == Some(shows.name);
        let edge = BorderColor::all(if focused { ACCENT } else { QUIET });
        if *border != edge {
            *border = edge;
        }
        let typed = fields.text(shows.name);
        let caret = if focused && time.elapsed_secs().fract() < 0.5 { "|" } else { "" };
        let (now, tone) = if typed.is_empty() && !focused { (shows.hint.clone(), Tone::Dim) } else if typed.is_empty() { (format!("{caret}{}", shows.hint), Tone::Dim) } else { (format!("{}{caret}", tail(typed, shows.fits)), Tone::Plain) };
        for (inside, mut text, mut color) in &mut insides {
            if inside.0 == shows.name && text.0 != now {
                (text.0, color.0) = (now.clone(), tone.color());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_field_makes_names() {
        assert_eq!(Accepts::Name.filter("My-Room 2!"), "my_room_2");
        assert_eq!(Accepts::Line.filter("https://a.b/C.git\n"), "https://a.b/C.git");
    }

    #[test]
    fn a_long_text_shows_its_end() {
        assert_eq!(tail("short", 10), "short");
        assert_eq!(tail("0123456789abcdef", 10), "...abcdef");
    }
}
