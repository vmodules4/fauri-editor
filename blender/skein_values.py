# Parsed BSN values (bsn.py) put into Blender: components as Skein components (only those whose
# every field Skein can edit), ShaderMaterial fields as the shader's Skein component on a
# material.

import json

import bpy

from engine_export.contract import SHADER_PREFIX


def registry():
    return json.loads(bpy.context.window_manager.skein.registry)


def hashed(type_path):
    # Skein keys long type paths by a hash (Blender property names stop at 63 characters).
    from engine_export.skein import hash_over_64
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


def add(target, path):
    """Inserts a Skein component on an object or a material."""
    bpy.context.window_manager.selected_component = path
    if isinstance(target, bpy.types.Material):
        with bpy.context.temp_override(material=target):
            bpy.ops.material.insert_component()
    else:
        with bpy.context.temp_override(object=target):
            bpy.ops.object.insert_component()
    return target.skein_two[len(target.skein_two) - 1]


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


# ShaderMaterial -> the shader's Skein component ------------------------------------------------

def shader_material(material, fields):
    """Puts the `shader::<stem>` component the editor lists for the file's shader on `material`;
    False when the registry has no such type (the shader is not in the project's assets)."""
    types = registry()
    shader = fields.get("shader", "")
    found = next((path for path, entry in types.items() if path.startswith(SHADER_PREFIX) and entry.get("shader") == shader), None)
    if found is None:
        return False
    schema = types[found]
    props = schema.get("properties", {})
    params = fields.get("params", {})
    group = getattr(add(material, found), hashed(found))
    for key, entry in props.items():
        inner = ref(entry)
        if key in ("blend", "cull"):
            value = fields.get(key, {"path": "Opaque" if key == "blend" else "Back"})["path"].rsplit("::", 1)[-1]
        elif key == "depth_write":
            value = fields.get(key, True)
        elif key == "order":
            value = float(fields.get(key, 0.0))
        elif key.startswith("texture"):
            value = fields.get(key, "")
        else:
            numbers = [float(n) for n in params.get(key, [])]
            if types[inner]["kind"] == "Struct":
                sub = getattr(group, key)
                for axis, number in zip("xyzw", numbers):
                    setattr(sub, axis, number)
                continue
            value = numbers[0] if numbers else 0.0
            if types[inner].get("type") != "float":
                value = int(value)
        setattr(group, key, value)
    # How it looks in Blender's viewport: its colour parameter, if it has one.
    color = params.get("color") or params.get("tint")
    if color and len(color) >= 3:
        material.diffuse_color = [float(c) for c in color[:3]] + [1.0]
    return True
