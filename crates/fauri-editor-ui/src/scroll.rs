//! The wheel scrolls the list under the cursor.

use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

/// A node the wheel scrolls.
#[derive(Component, Default)]
#[require(RelativeCursorPosition, ScrollPosition)]
pub struct Scrolls;

/// How far a step of the wheel goes.
const STEP: f32 = 44.0;

pub(crate) fn scroll(wheel: Res<AccumulatedMouseScroll>, mut lists: Query<(&RelativeCursorPosition, &ComputedNode, &mut ScrollPosition), With<Scrolls>>) {
    if wheel.delta.y == 0.0 {
        return;
    }
    let pixels = match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y * STEP,
        MouseScrollUnit::Pixel => wheel.delta.y,
    };
    for (cursor, node, mut position) in &mut lists {
        if cursor.cursor_over() {
            // Not past the end: the wheel back would seem to do nothing for a while.
            let most = (node.content_size().y - node.size().y).max(0.0) * node.inverse_scale_factor();
            position.0.y = (position.0.y - pixels).clamp(0.0, most);
        }
    }
}
