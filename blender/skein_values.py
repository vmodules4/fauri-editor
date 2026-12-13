# Parsed BSN values (bsn.py) put into Blender: components as Skein components (only those whose
# every field Skein can edit), StandardMaterial fields as a Principled material.

import json
import os

import bpy


def registry():
    return json.loads(bpy.context.window_manager.skein.registry)


def hashed(type_path):
    # Skein keys long type paths by a hash (Blender property names stop at 63 characters).
    from bl_ext.user_default.bevy_skein.property_groups import hash_over_64
    return hash_over_64(type_path)


def insert(obj, patch):
    """Adds the component to `obj` through Skein; False when Skein cannot hold all its data."""
    types = registry()
    path, value = patch["path"], patch["value"]
    if value is None and path not in types and "::" in path:
        # A unit variant of a component enum (`bevy_camera::visibility::Visibility::Hidden`).
        enum, variant = path.rsplit("::", 1)
        if is_component(types, enum) and types[enum].get("type") == "string":
            setattr(add(obj, enum), hashed(enum), variant)
            return True
        return False
    if not is_component(types, path):
        return False
    schema = types[path]
    if value is None:
        if schema["kind"] != "Struct" or schema.get("properties"):
            return False
        add(obj, path)
        return True
    if not fits(types, value, path):
        return False
    component = add(obj, path)
    if schema["kind"] == "TupleStruct":
        setattr(component, hashed(path), plain(types, value["items"][0], ref(schema["prefixItems"][0])))
    else:
        fill(types, getattr(component, hashed(path)), value, path)
    return True


def is_component(types, path):
    return path in types and "Component" in types[path].get("reflectTypes", [])


def add(obj, path):
    bpy.context.window_manager.selected_component = path
    with bpy.context.temp_override(object=obj):
        bpy.ops.object.insert_component()
    return obj.skein_two[len(obj.skein_two) - 1]


def ref(entry):
    return entry["type"]["$ref"].split("/")[-1]


def fits(types, value, path):
    schema = types.get(path)
    if schema is None:
        return False
    kind = schema["kind"]
    if kind == "Value":
        return isinstance(value, (bool, int, float, str))
    if kind == "Enum":
        return schema.get("type") == "string" and isinstance(value, dict) and set(value) == {"path"}
    if kind == "Struct":
        props = schema.get("properties", {})
        return isinstance(value, dict) and "fields" in value and all(
            key in props and fits(types, item, ref(props[key])) for key, item in value["fields"].items())
    if kind == "TupleStruct":
        items = schema.get("prefixItems", [])
        return len(items) == 1 and isinstance(value, dict) and len(value.get("items", [])) == 1 \
            and fits(types, value["items"][0], ref(items[0]))
    return False


def plain(types, value, path):
    """A value for a Blender property: a number, a flag, a string or an enum variant's name."""
    if isinstance(value, dict):
        return value["path"].rsplit("::", 1)[-1]
    if types[path].get("type") == "float":
        return float(value)
    return value


def fill(types, group, value, path):
    props = types[path].get("properties", {})
    for key, item in value["fields"].items():
        inner = ref(props[key])
        if types[inner]["kind"] == "Struct":
            fill(types, getattr(group, key), item, inner)
        else:
            setattr(group, key, plain(types, item, inner))


# StandardMaterial -> Principled BSDF ----------------------------------------------------------

def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def color(value, default):
    """A `bevy_color::color::Color` as linear RGBA."""
    if value is None:
        return default
    inner = value["items"][0]["fields"]
    rgba = [float(inner.get(k, 1.0)) for k in ("red", "green", "blue", "alpha")]
    if value["path"].endswith("::Srgba"):
        rgba = [srgb_to_linear(c) for c in rgba[:3]] + [rgba[3]]
    return rgba


def principled(material, fields, assets, report):
    material.use_nodes = True
    bsdf = material.node_tree.nodes["Principled BSDF"]
    base = color(fields.get("base_color"), [1.0, 1.0, 1.0, 1.0])
    bsdf.inputs["Base Color"].default_value = base
    bsdf.inputs["Alpha"].default_value = base[3]
    bsdf.inputs["Roughness"].default_value = float(fields.get("perceptual_roughness", 0.5))
    bsdf.inputs["Metallic"].default_value = float(fields.get("metallic", 0.0))
    texture = fields.get("base_color_texture")
    if texture:
        node = material.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(os.path.join(assets, texture), check_existing=True)
        material.node_tree.links.new(node.outputs["Color"], bsdf.inputs["Base Color"])
    emissive = fields.get("emissive")
    if emissive:
        e = [float(emissive["fields"].get(k, 0.0)) for k in ("red", "green", "blue")]
        bsdf.inputs["Emission Color"].default_value = e + [1.0]
        bsdf.inputs["Emission Strength"].default_value = 1.0
    material.use_backface_culling = not fields.get("double_sided", False)
    alpha = fields.get("alpha_mode")
    if alpha is not None and alpha.get("path", "").endswith("::Blend"):
        material.surface_render_method = "BLENDED"
    for key in fields:
        if key not in ("base_color", "base_color_texture", "perceptual_roughness", "metallic", "emissive", "double_sided", "alpha_mode", "cull_mode"):
            report.append(f"{material.name}: {key} not carried into Blender")
    if alpha is not None and not alpha.get("path", "").endswith(("::Blend", "::Opaque")):
        report.append(f"{material.name}: alpha mode {alpha.get('path')} not carried into Blender")
