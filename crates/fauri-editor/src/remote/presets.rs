//! Skein presets from the project's material files: for each shader type, `"default"` (the
//! first material using the shader) and one preset per material file (`m_candle_glow`), so a
//! component put on a Blender material starts from values the game already uses. Values are in
//! the form Skein exports (vectors as arrays, enums as variant names).

use std::path::Path;

use serde_json::{Map, Value, json};

use super::shaders::{self, ShaderType};

const HEADER: &str = "// jackdaw asset fauri_material::ShaderMaterial";

pub fn of_materials(assets: &Path, types: &[ShaderType]) -> Value {
    let mut out = Map::new();
    for path in shaders::files(assets, "bsn") {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        if !text.starts_with(HEADER) {
            continue;
        }
        let Some(file) = field(&text, "shader").and_then(|v| v.strip_prefix('"')?.strip_suffix('"').map(str::to_owned)) else { continue };
        let Some(shader) = types.iter().find(|t| t.file == file) else { continue };
        let value = values(&text, shader);
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let entry = out.entry(shader.type_path.clone()).or_insert_with(|| json!({})).as_object_mut().unwrap();
        entry.entry("default").or_insert_with(|| value.clone());
        entry.insert(name, value);
    }
    Value::Object(out)
}

/// One material file's values as a Skein component value.
fn values(text: &str, shader: &ShaderType) -> Value {
    let params = params(text);
    let mut out = Map::new();
    for (name, count, _) in &shader.params {
        let numbers = params.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()).unwrap_or_else(|| vec![0.0; *count as usize]);
        out.insert(name.clone(), if *count == 1 { json!(numbers.first().copied().unwrap_or(0.0)) } else { json!(numbers) });
    }
    let word = |key: &str, default: &str| field(text, key).unwrap_or(default).to_owned();
    out.insert("blend".into(), json!(word("blend", "Opaque")));
    out.insert("cull".into(), json!(word("cull", "Back")));
    out.insert("depth_write".into(), json!(word("depth_write", "true") == "true"));
    out.insert("order".into(), json!(word("order", "0.0").parse::<f64>().unwrap_or(0.0)));
    for slot in ["texture0", "texture1", "texture2", "texture3"] {
        out.insert(slot.into(), json!(word(slot, "\"\"").trim_matches('"')));
    }
    Value::Object(out)
}

/// `key: value` on a line of its own, without the trailing comma.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix(": ").map(|v| v.trim_end_matches(',')))
}

/// The `params: map[("name", [1.0, 2.0]), ...]` entries.
fn params(text: &str) -> Vec<(String, Vec<f64>)> {
    let Some(start) = text.find("params: map[") else { return Vec::new() };
    let body = &text[start..];
    let body = &body[..body.find("\n    ],").or_else(|| body.find("],\n")).unwrap_or(body.len())];
    body.split("(\"")
        .skip(1)
        .filter_map(|entry| {
            let (name, rest) = entry.split_once('"')?;
            let numbers = rest.split_once('[')?.1.split_once(']')?.0;
            Some((name.to_owned(), numbers.split(',').filter_map(|n| n.trim().parse().ok()).collect()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_material_file_reads() {
        let text = "// jackdaw asset fauri_material::ShaderMaterial\n#m\nfauri_material::ShaderMaterial {\n    shader: \"shaders/glow.wgsl\",\n    blend: Add,\n    depth_write: false,\n    params: map[\n        (\"color\", [1.0, 0.5, 0.25, 1.0]),\n        (\"intensity\", [0.6]),\n    ],\n    texture0: \"textures/t.png\",\n}\n";
        assert_eq!(field(text, "blend"), Some("Add"));
        assert_eq!(params(text), vec![("color".into(), vec![1.0, 0.5, 0.25, 1.0]), ("intensity".into(), vec![0.6])]);
        let shader = ShaderType { type_path: "shader::glow".into(), file: "shaders/glow.wgsl".into(), params: vec![("intensity".into(), 1, fauri_material::params::Scalar::F32), ("color".into(), 4, fauri_material::params::Scalar::F32)] };
        let value = values(text, &shader);
        assert_eq!(value["intensity"], json!(0.6));
        assert_eq!(value["color"], json!([1.0, 0.5, 0.25, 1.0]));
        assert_eq!((value["blend"].clone(), value["cull"].clone(), value["depth_write"].clone()), (json!("Add"), json!("Back"), json!(false)));
        assert_eq!(value["texture0"], json!("textures/t.png"));
    }
}
