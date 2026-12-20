//! A glTF mesh -> one geometry-only `.glb` per primitive, each primitive's material index beside
//! it. A mesh moved from the engine's files names them in its extras (`bsn_mesh`, `;`-separated,
//! one per primitive) and is written back there; a new mesh goes to
//! `models/<mesh>/<mesh>_<i>.glb`, as the FBX models are written. A file whose geometry is the
//! same (within float noise) is not written again.
//!
//! A primitive whose material has a normal map gets tangents (mikktspace, as Blender bakes its
//! maps with and shows them: Blender's own when the export has them, else computed here from
//! the same normals and UVs); one with colours (`COLOR_0`: Blender exports them for a material
//! that reads a Color Attribute) keeps them.

use std::collections::HashMap;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Mesh, PrimitiveTopology, VertexAttributeValues};

use super::mesh_glb::{Corner, MeshFile};
use crate::model::sanitize;
use crate::outputs::Outputs;

/// A primitive written to disk: the path a `Mesh3d` names, and its glTF material.
#[derive(Clone)]
pub struct Part {
    pub path: String,
    pub material: Option<usize>,
}

pub struct Meshes {
    generator: String,
    written: HashMap<usize, Vec<Part>>,
}

impl Meshes {
    pub fn new(generator: &str) -> Self {
        Self { generator: generator.to_owned(), written: HashMap::new() }
    }

    /// The parts of `mesh`, written on first use (a mesh shared by several objects once).
    pub fn parts(&mut self, mesh: &gltf::Mesh, blob: &[u8], assets: &Path, outputs: &mut Outputs) -> Result<Vec<Part>, String> {
        if let Some(parts) = self.written.get(&mesh.index()) {
            return Ok(parts.clone());
        }
        let name = sanitize(mesh.name().unwrap_or("mesh"));
        let extras: Option<serde_json::Value> = mesh.extras().as_ref().and_then(|raw| serde_json::from_str(raw.get()).ok());
        let own: Vec<String> = extras.as_ref().and_then(|e| e.get("bsn_mesh")).and_then(|v| v.as_str()).map(|s| s.split(';').map(|p| p.split('#').next().unwrap_or(p).to_owned()).collect()).unwrap_or_default();
        let mut parts = Vec::new();
        for (index, primitive) in mesh.primitives().enumerate() {
            let mapped = primitive.material().normal_texture().is_some();
            let file = triangles(&primitive, blob).and_then(|file| with_tangents(file, mapped)).map_err(|error| format!("mesh {name:?}: {error}"))?;
            let path = own.get(index).cloned().unwrap_or_else(|| format!("models/{name}/{name}_{index}.glb"));
            outputs.output(&path, same(&assets.join(&path), &file), || file.to_glb(&self.generator)).map_err(|error| format!("mesh {name:?}: {error}"))?;
            parts.push(Part { path: format!("{path}#Mesh0/Primitive0"), material: primitive.material().index() });
        }
        self.written.insert(mesh.index(), parts.clone());
        Ok(parts)
    }
}

/// The file at `path` holds this geometry already: same vertices in the same order (within
/// float noise: Blender's round trip moves normals by up to ~1e-3) and the same triangles.
fn same(path: &Path, file: &MeshFile) -> bool {
    let Ok(bytes) = std::fs::read(path) else { return false };
    let Ok(gltf) = gltf::Gltf::from_slice(&bytes) else { return false };
    let blob = gltf.blob.clone().unwrap_or_default();
    let Some(primitive) = gltf.meshes().next().and_then(|mesh| mesh.primitives().next()) else { return false };
    let Ok(old) = triangles(&primitive, &blob) else { return false };
    let close = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 2e-3);
    let alike = |a: &Corner, b: &Corner| close(&a.position, &b.position) && close(&a.normal, &b.normal) && close(&a.uv, &b.uv) && close(&a.tangent, &b.tangent) && close(&a.color, &b.color);
    (old.tangents, old.colors) == (file.tangents, file.colors)
        && old.indices() == file.indices()
        && old.vertices().len() == file.vertices().len()
        && old.vertices().iter().zip(file.vertices()).all(|(a, b)| alike(a, b))
}

/// The primitive's triangles, with the tangents and colours it has.
fn triangles(primitive: &gltf::Primitive, blob: &[u8]) -> Result<MeshFile, String> {
    if primitive.mode() != gltf::mesh::Mode::Triangles {
        return Err(format!("{:?} primitives are not converted", primitive.mode()));
    }
    let reader = primitive.reader(|buffer| matches!(buffer.source(), gltf::buffer::Source::Bin).then_some(blob));
    let positions: Vec<[f32; 3]> = reader.read_positions().ok_or("no positions")?.collect();
    let normals: Vec<[f32; 3]> = reader.read_normals().ok_or("no normals (export with normals)")?.collect();
    let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).map(|uv| uv.into_f32().collect()).unwrap_or_else(|| vec![[0.0; 2]; positions.len()]);
    let tangents: Option<Vec<[f32; 4]>> = reader.read_tangents().map(Iterator::collect);
    let colors: Option<Vec<[f32; 4]>> = reader.read_colors(0).map(|colors| colors.into_rgba_f32().collect());
    let indices: Vec<u32> = match reader.read_indices() {
        Some(indices) => indices.into_u32().collect(),
        None => (0..positions.len() as u32).collect(),
    };
    let mut file = MeshFile::new(tangents.is_some(), colors.is_some());
    for index in indices {
        let i = index as usize;
        let tangent = tangents.as_ref().map_or([0.0; 4], |tangents| tangents[i]);
        let color = colors.as_ref().map_or([0.0; 4], |colors| colors[i]);
        file.push(Corner { position: positions[i], normal: normals[i], uv: uvs[i], tangent, color });
    }
    Ok(file)
}

/// `file` with tangents exactly when its material has a normal map (`mapped`): computed from
/// its normals and UVs when the export carried none, dropped when nothing reads them.
fn with_tangents(file: MeshFile, mapped: bool) -> Result<MeshFile, String> {
    if file.tangents == mapped {
        return Ok(file);
    }
    let corners: Vec<Corner> = file.corners().collect();
    let mut out = MeshFile::new(mapped, file.colors);
    if !mapped {
        corners.into_iter().for_each(|corner| out.push(corner));
        return Ok(out);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.iter().map(|c| c.position).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, corners.iter().map(|c| c.normal).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners.iter().map(|c| c.uv).collect::<Vec<_>>());
    mesh.generate_tangents().map_err(|error| format!("its normal map needs tangents: {error}"))?;
    let Some(VertexAttributeValues::Float32x4(tangents)) = mesh.attribute(Mesh::ATTRIBUTE_TANGENT) else { return Err("its normal map needs tangents".into()) };
    for (corner, &tangent) in corners.into_iter().zip(tangents) {
        out.push(Corner { tangent, ..corner });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(colors: bool) -> MeshFile {
        let mut file = MeshFile::new(false, colors);
        let corner = |x: f32, y: f32| Corner { position: [x, y, 0.0], normal: [0.0, 0.0, 1.0], uv: [x, 1.0 - y], color: [x, y, 0.5, 1.0], ..Default::default() };
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            file.push(corner(x, y));
        }
        file
    }

    fn read_back(file: &MeshFile) -> MeshFile {
        let gltf = gltf::Gltf::from_slice(&file.to_glb("test")).expect("a glb");
        let blob = gltf.blob.clone().unwrap();
        triangles(&gltf.meshes().next().unwrap().primitives().next().unwrap(), &blob).expect("triangles")
    }

    /// A normal-mapped quad gets tangents along its U axis, and they and its colours survive
    /// the file.
    #[test]
    fn tangents_and_colours_are_written_and_read() {
        let file = with_tangents(quad(true), true).expect("tangents");
        assert!(file.tangents && file.colors);
        assert_eq!(file.vertices().len(), 4);
        for vertex in file.vertices() {
            assert!((vertex.tangent[0] - 1.0).abs() < 1e-4 && vertex.tangent[3].abs() == 1.0, "{:?}", vertex.tangent);
        }
        let back = read_back(&file);
        assert!(back.tangents && back.colors);
        assert_eq!(back.vertices().iter().map(|v| v.color).collect::<Vec<_>>(), file.vertices().iter().map(|v| v.color).collect::<Vec<_>>());
        assert_eq!(back.indices(), file.indices());
    }

    /// A mesh without either is the three attributes it always was; tangents nothing reads go.
    #[test]
    fn a_plain_mesh_stays_plain() {
        let plain = read_back(&quad(false));
        assert!(!plain.tangents && !plain.colors);
        let dropped = with_tangents(with_tangents(quad(false), true).unwrap(), false).unwrap();
        assert!(!dropped.tangents && dropped.vertices().len() == 4);
    }
}
