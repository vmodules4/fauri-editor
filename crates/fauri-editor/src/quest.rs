//! "Quest look" (K): the scene's lights as the native renderer on Quest draws them, in the Bevy
//! renderer too - no shadows, and only the `MAX_POINT_LIGHTS` point lights that matter most at
//! the camera (brightness over squared distance, as `fauri_graphics_native::lights::ordered`);
//! the others are switched off. Off again, every light is as its file says.

use bevy::prelude::*;
use fauri_editor_api::{EditorToggleApp, EditorToggles};
use fauri_graphics_native::lights::MAX_POINT_LIGHTS;

pub(crate) const QUEST_LOOK: &str = "Quest look";

/// A light's own values while the Quest look changes them.
#[derive(Component)]
struct Own {
    shadows: bool,
    intensity: f32,
}

pub(crate) fn plugin(app: &mut App) {
    app.add_editor_toggle(QUEST_LOOK, KeyCode::KeyK, false).add_systems(Update, (keep_own, (point_lights, other_lights)).chain());
}

/// Remembers each light's values when the look turns on; gives them back when it turns off.
fn keep_own(mut commands: Commands, toggles: Res<EditorToggles>, mut points: Query<(Entity, &mut PointLight, Option<&Own>)>, mut spots: Query<(Entity, &mut SpotLight, Option<&Own>)>, mut suns: Query<(Entity, &mut DirectionalLight, Option<&Own>)>) {
    let on = toggles.is_on(QUEST_LOOK);
    // Lights are written only when the look changes, so nothing is marked changed each frame.
    macro_rules! swap {
        ($query:ident, $intensity:ident) => {
            for (entity, mut light, own) in &mut $query {
                match (on, own) {
                    (true, None) => {
                        commands.entity(entity).insert(Own { shadows: light.shadow_maps_enabled, intensity: light.$intensity });
                    }
                    (false, Some(own)) => {
                        light.shadow_maps_enabled = own.shadows;
                        light.$intensity = own.intensity;
                        commands.entity(entity).remove::<Own>();
                    }
                    _ => {}
                }
            }
        };
    }
    swap!(points, intensity);
    swap!(spots, intensity);
    swap!(suns, illuminance);
}

/// The point lights the native renderer would keep at the camera, the rest off; no shadows.
fn point_lights(camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>, mut lights: Query<(Entity, &mut PointLight, &GlobalTransform, &Own)>) {
    let Some(eye) = camera.iter().find(|(camera, _)| camera.is_active).map(|(_, at)| at.translation()) else { return };
    let mut ranked: Vec<(f32, Entity)> = lights
        .iter()
        .map(|(entity, light, at, own)| {
            let color = light.color.to_linear();
            let luminance = 0.2126 * color.red + 0.7152 * color.green + 0.0722 * color.blue;
            (own.intensity * luminance / at.translation().distance_squared(eye).max(1.0), entity)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let kept: Vec<Entity> = ranked.iter().take(MAX_POINT_LIGHTS).map(|(_, entity)| *entity).collect();
    for (entity, mut light, _, own) in &mut lights {
        let intensity = if kept.contains(&entity) { own.intensity } else { 0.0 };
        if light.intensity != intensity || light.shadow_maps_enabled {
            light.intensity = intensity;
            light.shadow_maps_enabled = false;
        }
    }
}

fn other_lights(mut spots: Query<&mut SpotLight, With<Own>>, mut suns: Query<&mut DirectionalLight, With<Own>>) {
    for mut light in &mut spots {
        if light.shadow_maps_enabled {
            light.shadow_maps_enabled = false;
        }
    }
    for mut light in &mut suns {
        if light.shadow_maps_enabled {
            light.shadow_maps_enabled = false;
        }
    }
}
