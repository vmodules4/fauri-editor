//! Converts the Meta Interaction SDK hand model (`OpenXRLeftHand.fbx` / `OpenXRRightHand.fbx`,
//! the meshes `HandVisual` uses with the OpenXR hand skeleton) into a small skinned-mesh file
//! the XR shell builds a Bevy `SkinnedMesh` from.
//!
//! usage: `cargo run --manifest-path editor/Cargo.toml -p fauri-asset-import --release --bin hand -- <unity project> [output dir] [--dump]`
//!
//! The output dir defaults to the hand visuals crate, which embeds the files
//! (`engine/xr/fauri-graphics-xr-hands/src/assets`).
//!
//! Everything is written in OpenXR space (right-handed, Y up, metres) - the space the runtime
//! reports joint poses in - so a joint's world matrix from OpenXR times its inverse bind matrix
//! skins the mesh with no further conversion.
//!
//! File layout (little endian):
//!   magic "M3HAND1\0", u32 vertex count, u32 index count, u32 joint count
//!   per vertex: position f32x3, normal f32x3, uv f32x2, joints u16x4, weights f32x4
//!   indices u32 * index count
//!   per joint: u8 OpenXR joint index, f32x16 inverse bind matrix (column major)

use std::{fs, path::Path};

mod math;

use math::{invert, rigid, to_mat};

const SOURCES: [(&str, &str); 2] = [
    ("OpenXRLeftHand.fbx", "left.hand"),
    ("OpenXRRightHand.fbx", "right.hand"),
];
const SDK: &str = r"Packages\com.meta.xr.sdk.interaction@0a0b3efbe99d\Runtime";

/// XR_EXT_hand_tracking joint order.
const JOINTS: [&str; 26] = [
    "Palm", "Wrist",
    "ThumbMetacarpal", "ThumbProximal", "ThumbDistal", "ThumbTip",
    "IndexMetacarpal", "IndexProximal", "IndexIntermediate", "IndexDistal", "IndexTip",
    "MiddleMetacarpal", "MiddleProximal", "MiddleIntermediate", "MiddleDistal", "MiddleTip",
    "RingMetacarpal", "RingProximal", "RingIntermediate", "RingDistal", "RingTip",
    "LittleMetacarpal", "LittleProximal", "LittleIntermediate", "LittleDistal", "LittleTip",
];

fn joint_index(bone: &str) -> Option<usize> {
    // Bone names look like "XRHand_IndexProximal" (the prefab's transforms) or "L_IndexProximal".
    let tail = bone.rsplit(['_', ':']).next().unwrap_or(bone);
    JOINTS.iter().position(|joint| joint.eq_ignore_ascii_case(tail))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(unity) = args.next() else {
        eprintln!("usage: hand <unity project> [output dir] [--dump]");
        std::process::exit(2);
    };
    let assets = args.next().unwrap_or_else(|| "engine/xr/fauri-graphics-xr-hands/src/assets".into());
    let dump = args.any(|arg| arg == "--dump");

    for (source, target) in SOURCES {
        let path = Path::new(&unity).join(SDK).join("Meshes").join(source);
        match convert(&path, dump) {
            Ok(bytes) => {
                let target = Path::new(&assets).join(target);
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(&target, &bytes).unwrap();
                println!("{source} -> {} ({} bytes)", target.display(), bytes.len());
            }
            Err(error) => eprintln!("FAILED {source}: {error}"),
        }
    }
}

fn convert(path: &Path, dump: bool) -> Result<Vec<u8>, String> {
    let opts = ufbx::LoadOpts {
        target_axes: ufbx::CoordinateAxes::right_handed_y_up(),
        target_unit_meters: 1.0,
        space_conversion: ufbx::SpaceConversion::ModifyGeometry,
        generate_missing_normals: true,
        ..Default::default()
    };
    let scene = ufbx::load_file(path.to_str().unwrap(), opts).map_err(|error| format!("{error:?}"))?;

    let (node, mesh) = scene
        .nodes
        .iter()
        .find_map(|node| node.mesh.as_ref().filter(|mesh| !mesh.skin_deformers.is_empty()).map(|mesh| (node, mesh)))
        .ok_or("no skinned mesh")?;
    let skin = &mesh.skin_deformers[0];
    let geometry_to_world = to_mat(&node.geometry_to_world);

    // Clusters -> OpenXR joints.
    let mut cluster_joint = Vec::new();
    for cluster in skin.clusters.iter() {
        let name = cluster.bone_node.as_ref().map(|bone| bone.element.name.to_string()).unwrap_or_default();
        let joint = joint_index(&name).ok_or_else(|| format!("bone {name} is not an OpenXR joint"))?;
        cluster_joint.push(joint);
        if dump {
            let m = to_mat(&cluster.bind_to_world);
            let f = |v: [f64; 4]| format!("({:+.3},{:+.3},{:+.3})", v[0], v[1], v[2]);
            println!("  {name:<28} -> {:<18} pos {} x {} y {} z {}", JOINTS[joint], f(m[3]), f(m[0]), f(m[1]), f(m[2]));
        }
    }

    // Vertices: positions in world (bind) space.
    let transform = |p: ufbx::Vec3, w: f64| -> [f32; 3] {
        let m = &geometry_to_world;
        let v = [p.x, p.y, p.z, w];
        let mut out = [0.0f32; 3];
        for (row, item) in out.iter_mut().enumerate() {
            *item = (0..4).map(|col| m[col][row] * v[col]).sum::<f64>() as f32;
        }
        out
    };
    let normalize = |v: [f32; 3]| {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
        [v[0] / length, v[1] / length, v[2] / length]
    };

    let mut bytes = Vec::new();
    let mut vertex_data = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut vertex_count = 0u32;
    let mut tri = vec![0u32; mesh.max_face_triangles * 3];
    for face in mesh.faces.iter() {
        let count = mesh.triangulate_face(&mut tri, *face) as usize;
        for corner in &tri[..count * 3] {
            let i = *corner as usize;
            let control = mesh.vertex_indices[i] as usize;
            let position = transform(mesh.vertex_position[i], 1.0);
            let normal = normalize(transform(mesh.vertex_normal[i], 0.0));
            let uv = if mesh.vertex_uv.exists { mesh.vertex_uv[i] } else { ufbx::Vec2 { x: 0.0, y: 0.0 } };

            // Four strongest influences, renormalised.
            let skin_vertex = skin.vertices[control];
            let mut influences: Vec<(u16, f32)> = (0..skin_vertex.num_weights)
                .map(|k| {
                    let weight = skin.weights[(skin_vertex.weight_begin + k) as usize];
                    (weight.cluster_index as u16, weight.weight as f32)
                })
                .collect();
            influences.sort_by(|a, b| b.1.total_cmp(&a.1));
            influences.truncate(4);
            let total: f32 = influences.iter().map(|(_, w)| w).sum::<f32>().max(1e-6);
            while influences.len() < 4 {
                influences.push((0, 0.0));
            }

            for value in position.iter().chain(&normal) {
                vertex_data.extend_from_slice(&value.to_le_bytes());
            }
            // FBX has V up; Bevy samples with V down.
            vertex_data.extend_from_slice(&(uv.x as f32).to_le_bytes());
            vertex_data.extend_from_slice(&(1.0 - uv.y as f32).to_le_bytes());
            for (cluster, _) in &influences {
                vertex_data.extend_from_slice(&cluster.to_le_bytes());
            }
            for (_, weight) in &influences {
                vertex_data.extend_from_slice(&(weight / total).to_le_bytes());
            }
            indices.push(vertex_count);
            vertex_count += 1;
        }
    }

    bytes.extend_from_slice(b"M3HAND1\0");
    bytes.extend_from_slice(&vertex_count.to_le_bytes());
    bytes.extend_from_slice(&(indices.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(skin.clusters.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&vertex_data);
    for index in &indices {
        bytes.extend_from_slice(&index.to_le_bytes());
    }
    for (cluster, joint) in skin.clusters.iter().zip(&cluster_joint) {
        bytes.push(*joint as u8);
        // world (bind) -> bone. The FBX bones carry the centimetre scale (axes of length
        // 100); OpenXR joint poses are rigid, so bind to the rigid frame.
        let inverse_bind = invert(&rigid(to_mat(&cluster.bind_to_world)));
        for column in inverse_bind {
            for value in column {
                bytes.extend_from_slice(&(value as f32).to_le_bytes());
            }
        }
    }
    if dump {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for chunk in vertex_data.chunks(56) {
            for k in 0..3 {
                let v = f32::from_le_bytes(chunk[k * 4..k * 4 + 4].try_into().unwrap());
                min[k] = min[k].min(v);
                max[k] = max[k].max(v);
            }
        }
        println!("  bounds {min:?} .. {max:?}");
        println!("  {} vertices, {} triangles, {} joints", vertex_count, indices.len() / 3, skin.clusters.len());
    }
    Ok(bytes)
}
