# Every object of a game's .blend has a lasting id, the custom property `fauri_id` (exported as
# glTF extras, `SourceId` on the entity): the same after the object is renamed or moved in its
# tree, so the engine's editor and Blender mean the same object by it.
#
# An object without one gets an id made of its name - the same id whoever makes it, a person's
# Blender on save or the session's Blender without a window - and keeps it from then on. A
# copy (Shift+D copies the property) gets a new one; the object first by name keeps the old.

import bpy

KEY = "fauri_id"


def fnv(text):
    value = 0x811C9DC5
    for byte in text.encode("utf-8"):
        value = ((value ^ byte) * 0x01000193) & 0xFFFFFFFF
    return value


def assign():
    """Gives every object of this file (not the linked ones) its id."""
    used = set()
    for obj in sorted(bpy.data.objects, key=lambda obj: obj.name):
        if obj.library is not None:
            continue
        found = obj.get(KEY)
        if not isinstance(found, str) or len(found) != 8 or found in used:
            found, salt = f"{fnv(obj.name):08x}", 0
            while found in used:
                salt += 1
                found = f"{fnv(f'{obj.name}#{salt}'):08x}"
            obj[KEY] = found
        used.add(found)


def find(wanted):
    """The object of this file with one of the ids (the first id found wins), or None."""
    by_id = {obj.get(KEY): obj for obj in bpy.data.objects if obj.library is None and obj.get(KEY)}
    return next((by_id[one] for one in wanted if one in by_id), None)
