# The engine was called `eng` once. A .blend made then keeps its components under those type
# paths (Skein's values on an object, components written as `bsn:<type path>`) and the add-on's
# own marks under `eng_<name>`, so an opened file is moved to the names of now, in memory: it
# is on disk as it was until it is saved. The game files were saved so; this is for the ones
# of older branches and copies.

import re

import bpy

from .skein import hash_over_64

SKEIN = ("objects", "meshes", "materials", "lights", "cameras", "collections", "scenes")
KINDS = SKEIN + ("worlds", "screens", "workspaces", "images", "node_groups")
BEFORE = re.compile(r"\beng_(?=\w+::|(?:id|look|nodes|layout|ambient|backdrop|shader_look|watts)\b)")
NOW = "fauri_"


def now(text):
    return BEFORE.sub(NOW, text)


def apply():
    """Moves this file's names to those of now; how many there were."""
    count = 0
    for kind in KINDS:
        for item in getattr(bpy.data, kind):
            for component in getattr(item, "skein_two", []) if kind in SKEIN else []:
                count += move(component)
            for key in list(item.keys()):
                value = item[key]
                text = now(value) if isinstance(value, str) else value
                if now(key) != key or (isinstance(value, str) and text != value):
                    del item[key]
                    item[now(key)] = text
                    count += 1
    for world in bpy.data.worlds:
        for node in world.node_tree.nodes if world.node_tree else []:
            if now(node.name) != node.name:
                node.name = now(node.name)
                count += 1
    return count


def move(component):
    """One component's values from the key of its old type path to that of the new one."""
    before = component.selected_type_path
    path = now(before)
    if path == before:
        return 0
    values = component.bl_system_properties_get(do_create=True)
    old, new = hash_over_64(before), hash_over_64(path)
    if old in values:
        kept = values[old]
        values[new] = kept.to_dict() if hasattr(kept, "to_dict") else kept
        del values[old]
    component.selected_type_path = path
    return 1
