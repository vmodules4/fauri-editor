# The engine's crates were called eng_* once. A .blend made then keeps its components under
# those type paths (Skein's values on an object, components written as `bsn:<type path>`), so
# an opened file is moved to the names of now, in memory: it is on disk as it was until it is
# saved. The file properties the add-on itself writes (`eng_id`, `eng_nodes`, ...) keep their
# names: they are the format.

import re

import bpy

from .skein import hash_over_64

KINDS = ("objects", "meshes", "materials", "lights", "cameras", "collections", "scenes")
BEFORE = re.compile(r"\beng_(?=\w+::)")
NOW = "fauri_"


def now(text):
    return BEFORE.sub(NOW, text)


def apply():
    """Moves this file's components to the names of now; how many there were."""
    count = 0
    for kind in KINDS:
        for item in getattr(bpy.data, kind):
            for component in getattr(item, "skein_two", []):
                count += move(component)
            for key in [key for key in item.keys() if key.startswith("bsn:") and now(key) != key]:
                value = item[key]
                del item[key]
                item[now(key)] = now(value) if isinstance(value, str) else value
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
