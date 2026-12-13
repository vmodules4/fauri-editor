# Prefabs in Blender: a prefab file (.bsn whose root carries `Prefab`) becomes a collection named
# as the file, with `bsn_prefab` naming it; an `IsA` instance in a scene becomes an object
# instancing that collection, linked from the prefab's .blend (the import list's `blender`
# section says which .blend a prefab file is made from). An instance whose prefab has no .blend
# yet stays an empty with its `IsA` kept as text (the converter writes it back as it is).

import os

import bpy
from mathutils import Matrix, Quaternion, Vector

from engine_export import project

ISA = "jackdaw::prefab::components::IsA"
PREFAB = "jackdaw::prefab::components::Prefab"
TRANSFORM = "bevy_transform::components::transform::Transform"


def stem(path):
    return os.path.splitext(os.path.basename(path))[0]


def collection_for(roots, source):
    """Where the file's objects go: a prefab's own collection, else the scene's."""
    scene = bpy.context.scene.collection
    if len(roots) == 1 and any(p["path"] == PREFAB for p in roots[0]["patches"]):
        collection = bpy.data.collections.new(stem(source))
        collection["bsn_prefab"] = source
        scene.children.link(collection)
        return collection
    return scene


class Instances:
    def __init__(self, game, report):
        self.game = game
        self.report = report
        self.linked = {}
        jobs = project.jobs(game) if game else []
        self.blends = {target: project.blend_of(game, source) for source, target in jobs}

    def make(self, node, name):
        """An object instancing the prefab of the node's `IsA`, or None (no .blend for it)."""
        isa = next(p["value"] for p in node["patches"] if p["path"] == ISA)
        source = isa["fields"]["source"]
        collection = self.collection(source)
        if collection is None:
            self.report.append(f"{name}: prefab {source} has no .blend in import.ron, its IsA kept as text")
            return None
        obj = bpy.data.objects.new(name, None)
        obj.instance_type = "COLLECTION"
        obj.instance_collection = collection
        obj.empty_display_size = 0.05
        root = next((o for o in collection.objects if o.parent is None), None)
        root_matrix = root.matrix_basis.copy() if root else Matrix.Identity(4)
        # Jackdaw's instance transform is the root's, field by field; Blender puts the root
        # (with its own transform) inside the instance.
        obj.matrix_basis = instance_matrix(node, root_matrix) @ root_matrix.inverted()
        if any(len(child["patches"]) > 1 or child["children"] for child in node["children"] if not skeleton(child)):
            self.report.append(f"{name}: changes inside the instance left out (make a prefab variant)")
        return obj

    def collection(self, source):
        if source in self.linked:
            return self.linked[source]
        blend = self.blends.get(source)
        found = None
        if blend and os.path.isfile(blend):
            with bpy.data.libraries.load(blend, link=True, relative=True) as (there, here):
                here.collections = [name for name in there.collections if name == stem(source)]
            found = next(iter(here.collections), None)
        self.linked[source] = found
        return found


def skeleton(node):
    """A child of an instance that only marks where an inherited entity is (no override)."""
    return all(p["path"] == "jackdaw::prefab::components::PrefabEntityId" for p in node["patches"]) and all(skeleton(c) for c in node["children"])


def instance_matrix(node, root):
    """The instance's transform in Blender (Z up): its own fields, the root's where it has none."""
    location, rotation, scale = root.decompose()
    fields = next((p["value"] or {} for p in node["patches"] if p["path"] == TRANSFORM), {}).get("fields", {})
    if "translation" in fields:
        t = [float(fields["translation"]["fields"].get(a, 0.0)) for a in "xyz"]
        location = Vector((t[0], -t[2], t[1]))
    if "rotation" in fields:
        r = [float(fields["rotation"]["fields"].get(a, 1.0 if a == "w" else 0.0)) for a in "xyzw"]
        rotation = Quaternion((r[3], r[0], -r[2], r[1]))
    if "scale" in fields:
        s = [float(fields["scale"]["fields"].get(a, 1.0)) for a in "xyz"]
        scale = Vector((s[0], s[2], s[1]))
    return Matrix.LocRotScale(location, rotation, scale)
