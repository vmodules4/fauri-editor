//! A material file opened in the editor: shown on a sphere. A material file names its type in
//! its first line (`// jackdaw asset <type path>`); the preview is a one-entity scene made in
//! code that names the file as its `MeshMaterial3d<type>`, so the material is loaded, drawn and
//! loaded again on a change exactly as in a scene. A type this editor does not know (a game's
//! own material in the editor without the game's package) leaves the sphere without a material
//! and says so in the status.

use std::io::{BufRead, BufReader};
use std::path::Path;

use bevy::prelude::*;
use fauri_scene::{SceneSpawned, UnknownComponents};

use crate::{Act, open::Opened, source::Source};

const HEADER: &str = "// jackdaw asset ";

/// The material type a file holds, if it is a material file.
pub(crate) fn type_of(asset_dir: &Path, path: &str) -> Option<String> {
    let mut line = String::new();
    BufReader::new(std::fs::File::open(asset_dir.join(path)).ok()?).read_line(&mut line).ok()?;
    header(&line)
}

fn header(line: &str) -> Option<String> {
    line.trim_start_matches('\u{feff}').strip_prefix(HEADER).map(|kind| kind.trim().to_owned()).filter(|kind| !kind.is_empty())
}

/// The scene that shows the material file `path` of type `kind`: one entity named after the file.
pub(crate) fn preview(path: &str, kind: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".bsn");
    format!(
        "#\"{name}\"\nbevy_transform::components::transform::Transform\nbevy_camera::visibility::Visibility::Inherited\nbevy_pbr::mesh_material::MeshMaterial3d<{kind}>(\"{path}\")\n"
    )
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Update, dress.after(crate::open::watch));
}

/// The preview's entity gets the sphere and the selection (the Inspector then shows the
/// material's fields), each time it is spawned.
#[allow(clippy::too_many_arguments)]
fn dress(
    mut commands: Commands,
    mut opened: ResMut<Opened>,
    spawned: Query<Ref<SceneSpawned>>,
    unknown: Query<&UnknownComponents>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut sphere: Local<Option<Handle<Mesh>>>,
    source: Res<Source>,
    mut acts: MessageWriter<Act>,
) {
    let (Some(kind), Some(root)) = (opened.material.clone(), opened.root) else { return };
    let Ok(spawn) = spawned.get(root) else { return };
    if !spawn.is_added() {
        return;
    }
    let mesh = sphere.get_or_insert_with(|| {
        let ball = Sphere::new(0.5).mesh().uv(64, 32);
        meshes.add(ball.clone().with_generated_tangents().unwrap_or(ball))
    });
    for &entity in &spawn.roots {
        commands.entity(entity).insert(Mesh3d(mesh.clone()));
        // A shader being read keeps the Inspector.
        if source.path.is_none() {
            acts.write(Act::Select(Some(entity)));
        }
        if unknown.get(entity).is_ok_and(|unknown| !unknown.0.is_empty()) {
            opened.error = Some(format!("this editor does not know the material type {kind} (open the project with its own editor)"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_names_the_type() {
        assert_eq!(header("// jackdaw asset bevy_pbr::pbr_material::StandardMaterial\r\n").as_deref(), Some("bevy_pbr::pbr_material::StandardMaterial"));
        assert_eq!(header("#Manual"), None);
        assert_eq!(header("// jackdaw asset "), None);
    }

    #[test]
    fn preview_is_a_scene() {
        let text = preview("materials/lit.bsn", "a::B");
        assert!(text.starts_with("#\"lit\"\n"));
        assert!(text.contains("MeshMaterial3d<a::B>(\"materials/lit.bsn\")"));
    }
}
