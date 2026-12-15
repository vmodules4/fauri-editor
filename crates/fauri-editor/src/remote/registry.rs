//! The project's type registry as a file (`registry.json` beside `project.ron`): the component
//! types and all they are made of, with the material shaders' types. Blender's add-on and the
//! converter read the file, so neither needs the editor open; it is kept in git, where a change
//! of the game's types shows as a change of the file. The program that knows the game's types
//! writes it when it starts and on each `registry.schema` request, only when it differs: the
//! engine's editor for a project without code of its own, else the package the project names
//! (`types` in `project.ron`). The engine's editor on such a project leaves the file alone and
//! serves it, with the shaders as they are now.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use bevy::prelude::*;
use bevy::remote::BrpResult;
use bevy::remote::builtin_methods::export_registry_types;
use serde_json::{Map, Value};

use super::{Project, shaders};

pub(crate) const FILE: &str = "registry.json";

/// Bevy's registry cut down to the components and the project's material shaders.
pub(crate) fn schema(world: &World) -> BrpResult {
    let project = world.get_resource::<Project>();
    let kept = project.filter(|project| !project.writes).and_then(|project| serde_json::from_str::<Value>(&std::fs::read_to_string(project.dir.join(FILE)).ok()?).ok());
    let mut all = match kept {
        Some(file) => file,
        None => export_registry_types(In(None), world)?,
    };
    let Some(map) = all.as_object_mut() else { return Ok(all) };
    if let Some(project) = project {
        for shader in shaders::scan(&project.assets) {
            map.insert(shader.type_path.clone(), shader.schema());
        }
    }
    Ok(Value::Object(components(map).into_iter().map(|(path, entry)| (path, steady(entry))).collect()))
}

/// The entry with its `reflectTypes` in one order: Bevy lists them as its registry holds
/// them, which differs from one build to the next.
fn steady(mut entry: Value) -> Value {
    if let Some(types) = entry.get_mut("reflectTypes").and_then(Value::as_array_mut) {
        types.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    }
    entry
}

/// The component types and every type they refer to, by type path.
pub(crate) fn components(all: &Map<String, Value>) -> BTreeMap<String, Value> {
    let mut kept = BTreeSet::new();
    let mut todo: Vec<&str> = all.iter().filter(|(_, entry)| is_component(entry)).map(|(path, _)| path.as_str()).collect();
    while let Some(path) = todo.pop() {
        let Some((key, entry)) = all.get_key_value(path) else { continue };
        if kept.insert(key.as_str()) {
            refs(entry, &mut todo);
        }
    }
    kept.into_iter().map(|path| (path.to_owned(), all[path].clone())).collect()
}

fn is_component(entry: &Value) -> bool {
    entry.get("reflectTypes").and_then(Value::as_array).is_some_and(|types| types.iter().any(|t| t == "Component"))
}

/// Every `{"$ref": "#/$defs/<path>"}` below `value`.
fn refs<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::Object(map) => {
            if let Some(text) = map.get("$ref").and_then(Value::as_str) {
                out.push(text.strip_prefix("#/$defs/").unwrap_or(text));
            }
            map.values().for_each(|item| refs(item, out));
        }
        Value::Array(list) => list.iter().for_each(|item| refs(item, out)),
        _ => {}
    }
}

/// Writes `types` to the project's file unless it holds the same; true when written.
pub(crate) fn write(dir: &Path, types: &Value) -> std::io::Result<bool> {
    let file = dir.join(FILE);
    let text = serde_json::to_string_pretty(types)? + "\n";
    if std::fs::read_to_string(&file).is_ok_and(|old| old.replace("\r\n", "\n") == text) {
        return Ok(false);
    }
    std::fs::write(&file, text)?;
    Ok(true)
}

/// Brings the project's file up to date, and says so.
pub(crate) fn save(world: &World) {
    let Some(project) = world.get_resource::<Project>().filter(|project| project.writes) else { return };
    match schema(world).map_err(|error| error.message).and_then(|types| write(&project.dir, &types).map_err(|error| error.to_string())) {
        Ok(true) => info!("{FILE}: the project's types written"),
        Ok(false) => {}
        Err(error) => error!("{FILE}: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn components_keep_what_they_are_made_of() {
        let all = json!({
            "game::Seat": {"reflectTypes": ["Component"], "prefixItems": [{"type": {"$ref": "#/$defs/game::Role"}}]},
            "game::Role": {"oneOf": ["Mute"], "properties": {"at": {"type": {"$ref": "#/$defs/glam::Vec3"}}}},
            "glam::Vec3": {},
            "game::Settings": {"reflectTypes": ["Resource"], "properties": {"volume": {"type": {"$ref": "#/$defs/f32"}}}},
            "f32": {},
        });
        let kept: Vec<String> = components(all.as_object().unwrap()).into_keys().collect();
        assert_eq!(kept, ["game::Role", "game::Seat", "glam::Vec3"]);
    }
}
