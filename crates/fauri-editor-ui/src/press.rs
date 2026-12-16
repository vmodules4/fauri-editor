//! What is pressed: how it lights up under the cursor, and the message it makes.

use bevy::prelude::*;

/// A pressable element's colour at rest: it is lighter under the cursor.
#[derive(Component, Clone, Copy)]
pub struct Look(pub Color);

/// What a press of the element does.
#[derive(Component, Clone)]
pub struct Press<A>(pub A);

/// An element that does `A` was pressed.
#[derive(Message, Clone)]
pub struct Pressed<A>(pub A);

pub(crate) fn press<A: Clone + Send + Sync + 'static>(buttons: Query<(&Interaction, &Press<A>), Changed<Interaction>>, mut pressed: MessageWriter<Pressed<A>>) {
    for (interaction, press) in &buttons {
        if *interaction == Interaction::Pressed {
            pressed.write(Pressed(press.0.clone()));
        }
    }
}

/// The colour `lift` lighter; a see-through one becomes a light veil.
fn lighter(color: Color, lift: f32) -> Color {
    let base = color.to_srgba();
    if base.alpha == 0.0 {
        return if lift == 0.0 { color } else { Color::srgba(1.0, 1.0, 1.0, lift * 1.4) };
    }
    Color::srgba(base.red + lift, base.green + lift, base.blue + lift, base.alpha)
}

/// An element under the cursor is lighter, a pressed one lighter still.
pub(crate) fn hover(mut buttons: Query<(&Interaction, &Look, &mut BackgroundColor), Changed<Interaction>>) {
    for (interaction, look, mut color) in &mut buttons {
        let lift = match interaction {
            Interaction::None => 0.0,
            Interaction::Hovered => 0.06,
            Interaction::Pressed => 0.12,
        };
        color.0 = lighter(look.0, lift);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_see_through_row_shows_under_the_cursor() {
        assert_eq!(lighter(Color::NONE, 0.0), Color::NONE);
        assert!(lighter(Color::NONE, 0.06).alpha() > 0.05);
        assert_eq!(lighter(Color::srgb(0.2, 0.2, 0.2), 0.1).to_srgba().alpha, 1.0);
    }
}
