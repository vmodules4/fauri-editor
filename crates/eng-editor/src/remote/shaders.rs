//! The project's material shaders as types for Skein: `shader::<file stem>`, a struct with the
//! shader's parameters (`struct` at binding 0, by member name) and the material's pipeline
//! state and texture slots. The schema entry also says which file it is (`"shader"`), which the
//! converter writes into the material file.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// Pipeline state and textures of every `ShaderMaterial`, after the parameters.
pub const STATE: [(&str, &str); 8] = [
    ("blend", "eng_material::material::MaterialBlend"),
    ("cull", "eng_material::material::MaterialCull"),
    ("depth_write", "bool"),
    ("order", "f32"),
    ("texture0", "alloc::string::String"),
    ("texture1", "alloc::string::String"),
    ("texture2", "alloc::string::String"),
    ("texture3", "alloc::string::String"),
];

/// How a shader generated from Blender nodes starts (the converter's `blender/nodes`).
const GENERATED: &str = "// eng: generated from Blender nodes";

pub struct ShaderType {
    pub type_path: String,
    /// The shader file, relative to the assets folder (`shaders/candle_glow.wgsl`).
    pub file: String,
    /// Parameters: name, components (1..=4), scalar type.
    pub params: Vec<(String, u32, eng_material::params::Scalar)>,
}

/// Every `.wgsl` under `assets` with a material parameter struct.
pub fn scan(assets: &Path) -> Vec<ShaderType> {
    let mut found = Vec::new();
    for path in files(assets, "wgsl") {
        let Ok(source) = std::fs::read_to_string(&path) else { continue };
        // A shader the converter made of a material's Blender nodes is that material's alone:
        // nobody picks it from a list.
        if source.starts_with(GENERATED) {
            continue;
        }
        let file = relative(assets, &path);
        let Ok(members) = eng_material::params::members(&source, &file) else { continue };
        if members.is_empty() {
            continue;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let params = members.into_iter().map(|m| (m.name, m.count, m.scalar)).collect();
        found.push(ShaderType { type_path: format!("shader::{stem}"), file, params });
    }
    found
}

impl ShaderType {
    pub fn schema(&self) -> Value {
        let mut properties = Map::new();
        let mut order = Vec::new();
        let fields = self.params.iter().map(|(name, count, scalar)| (name.as_str(), field_type(*count, *scalar))).chain(STATE.iter().map(|(n, t)| (*n, t.to_string())));
        for (name, type_path) in fields {
            properties.insert(name.to_owned(), json!({ "type": { "$ref": format!("#/$defs/{type_path}") } }));
            order.push(name.to_owned());
        }
        let short = self.type_path.trim_start_matches("shader::");
        json!({
            "typePath": self.type_path,
            "shortPath": short,
            "crateName": "shader",
            "modulePath": "shader",
            "kind": "Struct",
            "type": "object",
            "additionalProperties": false,
            "properties": properties,
            "required": order,
            "reflectTypes": ["Component", "Default"],
            "shader": self.file,
        })
    }
}

fn field_type(count: u32, scalar: eng_material::params::Scalar) -> String {
    use eng_material::params::Scalar;
    let (one, vector) = match scalar {
        Scalar::F32 => ("f32", "Vec"),
        Scalar::I32 => ("i32", "IVec"),
        Scalar::U32 => ("u32", "UVec"),
    };
    if count == 1 { one.to_owned() } else { format!("glam::{vector}{count}") }
}

pub fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// Files with this extension under `root` (dot-folders left out).
pub fn files(root: &Path, extension: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(folder) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !entry.file_name().to_string_lossy().starts_with('.') {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == extension) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}
