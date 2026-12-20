//! What the Inspector shows of an entity, read from the world: its name, its Transform (position,
//! rotation in degrees, scale), each component with its fields by reflection, a component
//! without reflection by name only, and the components the editor does not know as the scene
//! file spells them. A material the entity draws with follows its component: the asset's fields.
//! The engine's own bookkeeping (global transforms, computed visibility,
//! hierarchy links, the outline the editor draws, the mesh a label draws itself with) is left out.

use bevy::asset::{ReflectAsset, ReflectHandle, UntypedHandle};
use bevy::ecs::reflect::{AppTypeRegistry, ReflectComponent};
use bevy::prelude::*;
use bevy::reflect::{PartialReflect, ReflectRef, TypeRegistry};
use fauri_scene::{UnknownComponents, unknown::short};

/// Components not shown, by short type name.
const HIDDEN: &[&str] = &[
    "Name", "Transform", "GlobalTransform", "PreviousGlobalTransform", "TransformTreeChanged", "InheritedVisibility", "ViewVisibility", "VisibilityClass", "Children", "ChildOf",
    "UnknownComponents", "SceneSpawned", "LocalizedText", "EdgeOutline", "HasEdgeLines", "SelectionOutline", "Aabb", "MeshTag",
];
/// What a `Label3d` draws itself with: not shown on a label.
const LABEL_OWN: &[&str] = &["Mesh3d", "MeshMaterial3d<", "NotShadowCaster", "NotShadowReceiver", "LabelOutline"];
/// How deep nested values are written out before `…`.
const DEPTH: usize = 2;

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Inspected {
    pub title: String,
    pub sections: Vec<Section>,
    /// A file's text, line by line (a shader picked in the Project panel).
    pub code: Vec<String>,
    /// A label's text key (`crate::texts`).
    pub key: Option<crate::texts::KeyView>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Section {
    pub title: String,
    /// Not applied: the editor does not know this type.
    pub unknown: bool,
    pub fields: Vec<(String, String)>,
}

pub(crate) fn inspect(world: &World, entity: Entity) -> Option<Inspected> {
    let entity_ref = world.get_entity(entity).ok()?;
    let registry = world.resource::<AppTypeRegistry>().read();
    let title = entity_ref.get::<Name>().map_or_else(|| format!("Entity {entity}"), |name| name.as_str().to_owned());
    let mut sections = Vec::new();
    if let Some(transform) = entity_ref.get::<Transform>() {
        let (y, x, z) = transform.rotation.to_euler(EulerRot::YXZ);
        let fields = vec![
            ("Position".into(), triple(transform.translation)),
            ("Rotation".into(), triple(Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI))),
            ("Scale".into(), triple(transform.scale)),
        ];
        sections.push(Section { title: "Transform".into(), unknown: false, fields });
    }
    let label = entity_ref.contains::<fauri_ui_core::Label3d>();
    for info in world.inspect_entity(entity).ok()? {
        let Some(type_id) = info.type_id() else { continue };
        let registration = registry.get(type_id);
        let name = registration.map_or_else(|| info.name().shortname().to_string(), |registration| registration.type_info().type_path_table().short_path().to_owned());
        if HIDDEN.iter().any(|hidden| name == *hidden || name.starts_with(&format!("{hidden}<"))) || (label && LABEL_OWN.iter().any(|own| name.starts_with(own))) {
            continue;
        }
        let value = registration.and_then(|registration| registration.data::<ReflectComponent>()).and_then(|component| component.reflect(entity_ref));
        let material = value.filter(|_| name.starts_with("MeshMaterial3d<")).and_then(|value| asset_section(world, value.as_partial_reflect(), &registry));
        let fields = value.map_or_else(|| vec![(String::new(), "(no reflection)".into())], |value| fields(value.as_partial_reflect(), &registry));
        sections.push(Section { title: name, unknown: false, fields });
        sections.extend(material);
    }
    for component in entity_ref.get::<UnknownComponents>().map(|unknown| unknown.0.as_slice()).unwrap_or_default() {
        sections.push(Section { title: short(&component.type_path).to_owned(), unknown: true, fields: component.fields.clone() });
    }
    Some(Inspected { title, sections, code: Vec::new(), key: crate::texts::key_view(world, entity) })
}

fn triple(value: Vec3) -> String {
    format!("{}  {}  {}", number(value.x), number(value.y), number(value.z))
}

/// Three decimals, without a minus on a value that rounds to zero.
fn number(value: f32) -> String {
    let text = format!("{value:.3}");
    if text == "-0.000" { "0.000".to_owned() } else { text }
}

/// A component's fields, named (a tuple's by index); a value with no fields is one line; a map
/// field is a row per entry (`field.key`, by key).
fn fields(value: &dyn PartialReflect, registry: &TypeRegistry) -> Vec<(String, String)> {
    if let Some(path) = handle_path(value, registry) {
        return vec![(String::new(), path)];
    }
    match value.reflect_ref() {
        ReflectRef::Struct(data) => (0..data.field_len())
            .flat_map(|index| {
                let name = data.name_at(index).unwrap_or("?");
                let field = data.field_at(index).unwrap();
                match field.reflect_ref() {
                    ReflectRef::Map(map) => {
                        let mut rows: Vec<_> = map.iter().map(|(key, value)| (format!("{name}.{}", key_text(key, registry)), text(value, registry, 1))).collect();
                        rows.sort();
                        rows
                    }
                    _ => vec![(name.to_owned(), text(field, registry, 0))],
                }
            })
            .collect(),
        ReflectRef::TupleStruct(data) if data.field_len() == 1 => fields(data.field(0).unwrap(), registry),
        ReflectRef::TupleStruct(data) => (0..data.field_len()).map(|index| (index.to_string(), text(data.field(index).unwrap(), registry, 0))).collect(),
        _ => vec![(String::new(), text(value, registry, 0))],
    }
}

/// A value as one line: numbers to three decimals, nested values `{a: 1, b: 2}` down to
/// [`DEPTH`], an asset handle as its path.
fn text(value: &dyn PartialReflect, registry: &TypeRegistry, depth: usize) -> String {
    if let Some(path) = handle_path(value, registry) {
        return path;
    }
    if let Some(value) = value.try_downcast_ref::<f32>() {
        return number(*value);
    }
    if let Some(value) = value.try_downcast_ref::<f64>() {
        return number(*value as f32);
    }
    let nested = |items: Vec<String>, open: &str, close: &str| if depth >= DEPTH { "…".to_owned() } else { format!("{open}{}{close}", items.join(", ")) };
    match value.reflect_ref() {
        ReflectRef::Struct(data) => nested((0..data.field_len()).map(|index| format!("{}: {}", data.name_at(index).unwrap_or("?"), text(data.field_at(index).unwrap(), registry, depth + 1))).collect(), "{", "}"),
        ReflectRef::TupleStruct(data) => nested((0..data.field_len()).map(|index| text(data.field(index).unwrap(), registry, depth + 1)).collect(), "(", ")"),
        ReflectRef::Tuple(data) => nested((0..data.field_len()).map(|index| text(data.field(index).unwrap(), registry, depth + 1)).collect(), "(", ")"),
        ReflectRef::Enum(data) => {
            let items: Vec<String> = (0..data.field_len()).map(|index| text(data.field_at(index).unwrap(), registry, depth + 1)).collect();
            if items.is_empty() { data.variant_name().to_owned() } else { format!("{}{}", data.variant_name(), nested(items, "(", ")")) }
        }
        // A short list (a vector's numbers, say) shows its values.
        ReflectRef::List(data) if data.len() <= 4 => nested(data.iter().map(|item| text(item, registry, depth + 1)).collect(), "[", "]"),
        ReflectRef::List(data) => format!("[{} items]", data.len()),
        ReflectRef::Array(data) => format!("[{} items]", data.len()),
        ReflectRef::Map(data) => format!("{{{} entries}}", data.len()),
        ReflectRef::Set(data) => format!("{{{} items}}", data.len()),
        _ => {
            let debug = format!("{value:?}");
            if debug.chars().count() > 60 { format!("{}…", debug.chars().take(60).collect::<String>()) } else { debug }
        }
    }
}

/// A map key: a string as it is.
fn key_text(key: &dyn PartialReflect, registry: &TypeRegistry) -> String {
    key.try_downcast_ref::<String>().cloned().unwrap_or_else(|| text(key, registry, 1))
}

/// An asset handle as the asset's path (or `(made in code)`).
fn handle_path(value: &dyn PartialReflect, registry: &TypeRegistry) -> Option<String> {
    Some(handle(value, registry)?.path().map_or_else(|| "(made in code)".to_owned(), ToString::to_string))
}

fn handle(value: &dyn PartialReflect, registry: &TypeRegistry) -> Option<UntypedHandle> {
    let reflected = value.try_as_reflect()?;
    registry.get_type_data::<ReflectHandle>(reflected.reflect_type_info().type_id())?.downcast_handle_untyped(reflected.as_any())
}

/// The asset a component holds (`MeshMaterial3d(handle)`), as a section of its fields; nothing
/// while it is loading or when its type has no reflection.
fn asset_section(world: &World, component: &dyn PartialReflect, registry: &TypeRegistry) -> Option<Section> {
    let held = match component.reflect_ref() {
        ReflectRef::TupleStruct(data) if data.field_len() == 1 => handle(data.field(0)?, registry)?,
        _ => handle(component, registry)?,
    };
    let registration = registry.get(held.type_id())?;
    let asset = registration.data::<ReflectAsset>()?.get(world, held.id())?;
    let title = format!("Material: {}", registration.type_info().type_path_table().short_path());
    Some(Section { title, unknown: false, fields: fields(asset.as_partial_reflect(), registry) })
}
