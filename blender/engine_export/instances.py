# Prefab instances: an object instancing a collection is an instance of the prefab that
# collection is. Before the export each such object gets `bsn_prefab` (exported as glTF extras)
# with the prefab's file: the collection's own `bsn_prefab`, or the target the import list gives
# the .blend the collection is linked from. The converter writes an `IsA` there and leaves out
# the expanded copy the export makes of the collection.

import bpy

from . import project


def mark_lights():
    """A light's Shadow box as `bsn_shadows` on its object (glTF lights carry no shadows)."""
    for obj in bpy.data.objects:
        if obj.type == "LIGHT":
            obj["bsn_shadows"] = bool(obj.data.use_shadow)


def links():
    """The .blend files this one links collections (its prefabs) or materials (the shared
    library) from: a change of one changes this file's assets. A library of node groups only
    (the shaders' looks) changes none."""
    used = {collection.library for collection in bpy.data.collections if collection.library is not None}
    for material in bpy.data.materials:
        linked = material.override_library.reference if material.override_library is not None else material
        if linked is not None and linked.library is not None:
            used.add(linked.library)
    return [bpy.path.abspath(library.filepath) for library in bpy.data.libraries if library in used]


def mark(targets):
    """Marks every collection instance (`targets`: the list's .blend files -> what they
    become); an error text, or None."""
    for obj in bpy.data.objects:
        collection = obj.instance_collection if obj.instance_type == "COLLECTION" else None
        if collection is None:
            if "bsn_prefab" in obj:
                del obj["bsn_prefab"]
            continue
        target = collection.get("bsn_prefab")
        if not target and collection.library:
            target = targets.get(project.key(bpy.path.abspath(collection.library.filepath)))
        if not target:
            return f"{obj.name}: collection {collection.name} is no prefab: link it from a .blend in import.ron, or give the collection a bsn_prefab property."
        obj["bsn_prefab"] = target
    return None
