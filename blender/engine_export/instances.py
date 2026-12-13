# Prefab instances: an object instancing a collection is an instance of the prefab that
# collection is. Before the export each such object gets `bsn_prefab` (exported as glTF extras)
# with the prefab's file: the collection's own `bsn_prefab`, or the target the import list gives
# the .blend the collection is linked from. The converter writes an `IsA` there and leaves out
# the expanded copy the export makes of the collection.

import os

import bpy

from . import project


def mark_lights():
    """A light's Shadow box as `bsn_shadows` on its object (glTF lights carry no shadows)."""
    for obj in bpy.data.objects:
        if obj.type == "LIGHT":
            obj["bsn_shadows"] = bool(obj.data.use_shadow)


def mark(game):
    """Marks every collection instance; an error text, or None."""
    targets = {project.blend_of(game, source): target for source, target in project.jobs(game)}
    for obj in bpy.data.objects:
        collection = obj.instance_collection if obj.instance_type == "COLLECTION" else None
        if collection is None:
            if "bsn_prefab" in obj:
                del obj["bsn_prefab"]
            continue
        target = collection.get("bsn_prefab")
        if not target and collection.library:
            library = os.path.normcase(os.path.abspath(bpy.path.abspath(collection.library.filepath)))
            target = targets.get(library)
        if not target:
            return f"{obj.name}: collection {collection.name} is no prefab: link it from a .blend in import.ron, or give the collection a bsn_prefab property."
        obj["bsn_prefab"] = target
    return None
