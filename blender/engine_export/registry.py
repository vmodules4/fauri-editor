# The game's component types in Blender: the game's registry.json (beside import.ron; the
# game's editor writes it, git keeps it) is what Skein works with. `sync` loads it into this
# .blend when the file's copy differs, so nobody presses Fetch Type Registry; `stale` lists the
# components of this .blend the game's types no longer hold (a type or a field renamed or
# removed in the code), which Skein would leave out of the export without a word.

import json
import os

import bpy

FILE = "registry.json"
BLOCK = "skein-registry.json"
KINDS = ("objects", "meshes", "materials", "lights", "cameras", "collections", "scenes")


def sync(game):
    """Makes Skein's types those of the game's file; an error text, or None."""
    path = os.path.join(game, FILE)
    if not os.path.isfile(path):
        return f"{FILE} is not in {game}: start the game's editor once, it writes the file."
    with open(path, encoding="utf-8") as file:
        types = json.load(file)
    block = bpy.data.texts.get(BLOCK) or bpy.data.texts.new(BLOCK)
    if parsed(block.as_string()) != types:
        block.clear()
        block.write(json.dumps(types, indent=1))
    if parsed(bpy.context.window_manager.skein.registry) != types:
        bpy.ops.wm.reload_skein_registry()
    from . import renamed
    moved = renamed.apply()
    if moved:
        print(f"Engine: {moved} component(s) moved to the engine's crate names of now")
    return None


def parsed(text):
    try:
        return json.loads(text)
    except ValueError:
        return None


def stale():
    """What this file's components hold that the game's types do not, as lines."""
    from .skein import hash_over_64
    types = parsed(bpy.context.window_manager.skein.registry) or {}
    lines = []
    for kind in KINDS:
        for item in getattr(bpy.data, kind):
            for component in getattr(item, "skein_two", []):
                path = component.selected_type_path
                if path not in types:
                    lines.append(f"{item.name}: component {path} is not among the game's types")
                    continue
                for field in leftovers(component, hash_over_64(path)):
                    lines.append(f"{item.name}: {path} has no {field} now, its value would be lost")
    return lines


def stored(group):
    """The values Blender keeps for a property group's properties, by name."""
    get = getattr(group, "bl_system_properties_get", None)
    found = get() if get else group
    return found if found is not None else {}


def leftovers(group, name):
    """Stored values below `group.<name>` that its type has no property for, as dotted names."""
    value = stored(group).get(name) if name in stored(group) else None
    inner = getattr(group, name, None)
    if value is None or not hasattr(value, "keys") or not isinstance(inner, bpy.types.PropertyGroup):
        return []
    found = []
    for key in value.keys():
        if key not in inner.bl_rna.properties:
            found.append(key)
        else:
            found.extend(f"{key}.{rest}" for rest in leftovers(inner, key))
    return found
