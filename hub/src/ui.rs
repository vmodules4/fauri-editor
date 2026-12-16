//! The hub's look, in one place: the colours and the few pieces every page is made of - a
//! label, the two kinds of button (the page's main action, and the rest), a chip (a state in a
//! word), a card (a thing with its line and what can be done with it), a heading, a text field,
//! and the spinner: the turning ring of dots beside anything that takes time, so that waiting
//! does not look like nothing happening.

use bevy::prelude::*;

use crate::Does;

pub const BACKGROUND: Color = Color::srgb(0.11, 0.11, 0.13);
pub const SIDE: Color = Color::srgb(0.085, 0.085, 0.1);
pub const CARD: Color = Color::srgb(0.16, 0.16, 0.19);
pub const FIELD: Color = Color::srgb(0.07, 0.07, 0.085);
/// The main action of a row.
pub const ACCENT: Color = Color::srgb(0.22, 0.38, 0.62);
/// Every other button.
pub const QUIET: Color = Color::srgb(0.24, 0.24, 0.29);
/// The sidebar's open section.
pub const CHOSEN: Color = Color::srgb(0.17, 0.22, 0.31);
pub const TEXT: Color = Color::srgb(0.9, 0.9, 0.92);
pub const DIM: Color = Color::srgb(0.58, 0.59, 0.64);
pub const GOOD: Color = Color::srgb(0.45, 0.8, 0.55);
pub const WARN: Color = Color::srgb(0.95, 0.75, 0.35);
pub const BAD: Color = Color::srgb(0.95, 0.5, 0.42);

/// A button's colour at rest: it is lighter under the cursor.
#[derive(Component, Clone, Copy)]
pub struct Look(pub Color);

pub fn label(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color))
}

fn press(parent: &mut ChildSpawnerCommands, text: &str, does: Does, color: Color) {
    let node = Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)), flex_shrink: 0.0, border_radius: BorderRadius::all(Val::Px(3.0)), ..default() };
    parent.spawn((Button, node, BackgroundColor(color), Look(color), does)).with_child(label(text, 14.0, TEXT));
}

/// The main action of its row.
pub fn button(parent: &mut ChildSpawnerCommands, text: &str, does: Does) {
    press(parent, text, does, ACCENT);
}

/// An action beside the main one.
pub fn quiet(parent: &mut ChildSpawnerCommands, text: &str, does: Does) {
    press(parent, text, does, QUIET);
}

/// A state in a word or two, in its colour.
pub fn chip(parent: &mut ChildSpawnerCommands, text: &str, color: Color) {
    let node = Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), border_radius: BorderRadius::all(Val::Px(9.0)), ..default() };
    parent.spawn((node, BorderColor::all(color.with_alpha(0.55)))).with_child(label(text, 12.0, color));
}

/// What takes the room between a column's top and what is to sit at its bottom.
pub fn spacer_down(parent: &mut ChildSpawnerCommands) {
    parent.spawn(Node { flex_grow: 1.0, min_height: Val::Px(0.0), ..default() });
}

/// What takes the room between a row's left and right ends.
pub fn spacer(parent: &mut ChildSpawnerCommands) {
    parent.spawn(Node { flex_grow: 1.0, ..default() });
}

/// A card: a title, a dim line under it, then what `more` puts at its right end.
pub fn card(list: &mut ChildSpawnerCommands, title: impl Into<String>, line: impl Into<String>, more: impl FnOnce(&mut ChildSpawnerCommands)) {
    let node = Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)), column_gap: Val::Px(8.0), align_items: AlignItems::Center, flex_shrink: 0.0, border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
    let (title, line) = (title.into(), line.into());
    list.spawn((node, BackgroundColor(CARD))).with_children(|card| {
        card.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_shrink: 1.0, min_width: Val::Px(0.0), row_gap: Val::Px(2.0), overflow: Overflow::clip_x(), ..default() }).with_children(|text| {
            text.spawn(label(title, 15.0, TEXT));
            if !line.is_empty() {
                text.spawn(label(line, 12.0, DIM));
            }
        });
        more(card);
    });
}

/// The name of a group of cards.
pub fn heading(list: &mut ChildSpawnerCommands, text: &str) {
    list.spawn((Node { margin: UiRect::top(Val::Px(8.0)), flex_shrink: 0.0, ..default() }, label(text.to_uppercase(), 12.0, DIM)));
}

/// A line of plain words among the cards.
pub fn note(list: &mut ChildSpawnerCommands, text: impl Into<String>) {
    list.spawn((Node { flex_shrink: 0.0, ..default() }, label(text, 13.0, DIM)));
}

/// The box the keyboard types into: what is typed with the caret, else what to type.
pub fn field(parent: &mut ChildSpawnerCommands, typed: &str, hint: &str) {
    let node = Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)), min_width: Val::Px(260.0), flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), border_radius: BorderRadius::all(Val::Px(3.0)), ..default() };
    let (text, color) = if typed.is_empty() { (hint.to_owned(), DIM) } else { (format!("{typed}_"), TEXT) };
    parent.spawn((node, BackgroundColor(FIELD), BorderColor::all(ACCENT))).with_child(label(text, 14.0, color));
}

/// A button under the cursor is lighter, a pressed one lighter still.
pub fn hover(mut buttons: Query<(&Interaction, &Look, &mut BackgroundColor), Changed<Interaction>>) {
    for (interaction, look, mut color) in &mut buttons {
        let lift = match interaction {
            Interaction::None => 0.0,
            Interaction::Hovered => 0.06,
            Interaction::Pressed => 0.12,
        };
        let base = look.0.to_srgba();
        color.0 = Color::srgba(base.red + lift, base.green + lift, base.blue + lift, base.alpha);
    }
}

/// A dot of a spinner: which one of the ring.
#[derive(Component)]
pub struct Dot(u8);

const DOTS: u8 = 8;

/// The turning ring of dots: something is going on. `size`: its width and height.
pub fn spinner(parent: &mut ChildSpawnerCommands, size: f32, color: Color) {
    let dot = size * 0.2;
    parent.spawn(Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() }).with_children(|ring| {
        for index in 0..DOTS {
            let angle = std::f32::consts::TAU * f32::from(index) / f32::from(DOTS);
            let (x, y) = ((size - dot) * 0.5 * (1.0 + angle.sin()), (size - dot) * 0.5 * (1.0 - angle.cos()));
            let node = Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(y), width: Val::Px(dot), height: Val::Px(dot), border_radius: BorderRadius::all(Val::Percent(50.0)), ..default() };
            ring.spawn((node, BackgroundColor(color), Dot(index)));
        }
    });
}

/// A chip with a spinner in it: a state that is a process.
pub fn busy_chip(parent: &mut ChildSpawnerCommands, text: &str, color: Color) {
    let node = Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), column_gap: Val::Px(6.0), align_items: AlignItems::Center, flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), border_radius: BorderRadius::all(Val::Px(9.0)), ..default() };
    parent.spawn((node, BorderColor::all(color.with_alpha(0.55)))).with_children(|chip| {
        spinner(chip, 11.0, color);
        chip.spawn(label(text, 12.0, color));
    });
}

/// A card that says what is going on now, with a spinner.
pub fn working(list: &mut ChildSpawnerCommands, title: impl Into<String>, line: impl Into<String>) {
    let node = Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)), column_gap: Val::Px(12.0), align_items: AlignItems::Center, flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
    let (title, line) = (title.into(), line.into());
    list.spawn((node, BackgroundColor(CARD), BorderColor::all(ACCENT))).with_children(|card| {
        spinner(card, 22.0, TEXT);
        card.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|text| {
            text.spawn(label(title, 15.0, TEXT));
            if !line.is_empty() {
                text.spawn(label(line, 12.0, DIM));
            }
        });
    });
}

/// The ring turns: the brightest dot goes round once a second, the others fade behind it.
pub fn spin(time: Res<Time>, mut dots: Query<(&Dot, &mut BackgroundColor)>) {
    let head = time.elapsed_secs().fract() * f32::from(DOTS);
    for (dot, mut color) in &mut dots {
        let behind = (head - f32::from(dot.0)).rem_euclid(f32::from(DOTS)) / f32::from(DOTS);
        color.0.set_alpha(0.15 + 0.85 * (1.0 - behind).powi(2));
    }
}
