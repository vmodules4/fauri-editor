//! Binary glTF 2.0 writer for one primitive of a Blender mesh: positions, normals, UVs, and -
//! where the mesh has them - tangents (a normal map reads them) and colours (`COLOR_0`, linear).

use std::collections::HashMap;

use crate::glb::container;

/// One corner of a triangle. `tangent` and `color` count only in a mesh that has them.
#[derive(Clone, Copy, Default)]
pub struct Corner {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// xyz, and the bitangent's sign in w.
    pub tangent: [f32; 4],
    pub color: [f32; 4],
}

impl Corner {
    fn key(&self) -> [u32; 16] {
        let mut key = [0; 16];
        let values = self.position.iter().chain(&self.normal).chain(&self.uv).chain(&self.tangent).chain(&self.color);
        for (slot, value) in key.iter_mut().zip(values) {
            *slot = value.to_bits();
        }
        key
    }
}

pub struct MeshFile {
    pub tangents: bool,
    pub colors: bool,
    vertices: Vec<Corner>,
    indices: Vec<u32>,
    lookup: HashMap<[u32; 16], u32>,
}

impl MeshFile {
    pub fn new(tangents: bool, colors: bool) -> Self {
        Self { tangents, colors, vertices: Vec::new(), indices: Vec::new(), lookup: HashMap::new() }
    }

    /// Adds one triangle corner, welding identical vertices.
    pub fn push(&mut self, mut corner: Corner) {
        if !self.tangents {
            corner.tangent = [0.0; 4];
        }
        if !self.colors {
            corner.color = [0.0; 4];
        }
        let next = self.vertices.len() as u32;
        let index = *self.lookup.entry(corner.key()).or_insert(next);
        if index == next {
            self.vertices.push(corner);
        }
        self.indices.push(index);
    }

    pub fn vertices(&self) -> &[Corner] {
        &self.vertices
    }

    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    /// Every triangle corner in order, not welded.
    pub fn corners(&self) -> impl Iterator<Item = Corner> + '_ {
        self.indices.iter().map(|&index| self.vertices[index as usize])
    }

    /// The mesh as a `.glb` file; `generator` is written as its `asset.generator`.
    pub fn to_glb(&self, generator: &str) -> Vec<u8> {
        let count = self.vertices.len();
        let mut bin: Vec<u8> = Vec::new();
        let mut views = Vec::new();
        let mut accessors = Vec::new();
        let mut attributes = Vec::new();
        let mut put = |name: &str, kind: &str, extra: String, values: Vec<f32>| {
            let offset = bin.len();
            for value in &values {
                bin.extend_from_slice(&value.to_le_bytes());
            }
            attributes.push(format!(r#""{name}":{}"#, views.len()));
            accessors.push(format!(r#"{{"bufferView":{},"componentType":5126,"count":{count},"type":"{kind}"{extra}}}"#, views.len()));
            views.push(format!(r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{},"target":34962}}"#, values.len() * 4));
        };
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for vertex in &self.vertices {
            for axis in 0..3 {
                min[axis] = min[axis].min(vertex.position[axis]);
                max[axis] = max[axis].max(vertex.position[axis]);
            }
        }
        let bounds = format!(r#","min":[{},{},{}],"max":[{},{},{}]"#, min[0], min[1], min[2], max[0], max[1], max[2]);
        put("POSITION", "VEC3", bounds, self.vertices.iter().flat_map(|v| v.position).collect());
        put("NORMAL", "VEC3", String::new(), self.vertices.iter().flat_map(|v| v.normal).collect());
        put("TEXCOORD_0", "VEC2", String::new(), self.vertices.iter().flat_map(|v| v.uv).collect());
        if self.tangents {
            put("TANGENT", "VEC4", String::new(), self.vertices.iter().flat_map(|v| v.tangent).collect());
        }
        if self.colors {
            put("COLOR_0", "VEC4", String::new(), self.vertices.iter().flat_map(|v| v.color).collect());
        }
        let offset = bin.len();
        for index in &self.indices {
            bin.extend_from_slice(&index.to_le_bytes());
        }
        let indices = views.len();
        accessors.push(format!(r#"{{"bufferView":{indices},"componentType":5125,"count":{},"type":"SCALAR"}}"#, self.indices.len()));
        views.push(format!(r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{},"target":34963}}"#, self.indices.len() * 4));
        let json = format!(
            concat!(
                r#"{{"asset":{{"version":"2.0","generator":"{generator}"}},"#,
                r#""scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"#,
                r#""meshes":[{{"primitives":[{{"attributes":{{{attributes}}},"indices":{indices}}}]}}],"#,
                r#""buffers":[{{"byteLength":{total}}}],"bufferViews":[{views}],"accessors":[{accessors}]}}"#,
            ),
            generator = generator.replace(['\\', '"'], ""),
            attributes = attributes.join(","),
            indices = indices,
            total = bin.len(),
            views = views.join(","),
            accessors = accessors.join(","),
        );
        container(json.into_bytes(), bin)
    }
}
