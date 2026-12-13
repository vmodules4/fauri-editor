# A scene or prefab file (.bsn) -> a .blend, for moving the engine's scenes into Blender:
#
#   blender --background --python editor/blender/import_bsn.py -- <assets dir> <file.bsn> <out.blend>
#
# The project's editor must be open (Skein reads the component types from it, port 15702).
#
# * each entity -> an object (an empty without a mesh), Bevy's Y-up turned into Blender's Z-up;
# * Mesh3d -> the mesh of its .glb; a child "<name> [i]" with the i-th submesh is joined back
#   into its parent as material slot i (the converter splits it again);
# * StandardMaterial files -> Principled materials named as the file, textures from the assets;
#   other material files are referenced by path (custom property `bsn_material`);
# * components Skein edits -> Skein components; others (lists, maps, the game's assets) are kept
#   as BSN text in custom properties `bsn:<type path>`, exported as glTF extras;
# * Transform, Visibility::Inherited, Children, Prefab and PrefabEntityId are the converter's.

import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(__file__))
import bsn  # noqa: E402
from bsn_emit import emit  # noqa: E402
import skein_values  # noqa: E402

OWN = (
    "bevy_transform::components::transform::Transform",
    "bevy_camera::visibility::Visibility::Inherited",
    "jackdaw::prefab::components::Prefab",
    "jackdaw::prefab::components::PrefabEntityId",
    "bevy_mesh::components::Mesh3d",
)
MATERIAL = "bevy_pbr::mesh_material::MeshMaterial3d<"


def main():
    assets, source, out = sys.argv[sys.argv.index("--") + 1:][:3]
    assets = os.path.abspath(assets)
    print("FETCH", bpy.ops.wm.fetch_type_registry())
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    builder = Builder(assets)
    with open(os.path.join(assets, source), encoding="utf-8") as file:
        roots = bsn.parse(file.read())
    for root in roots:
        builder.node(root, None)
    for line in builder.report:
        print("note", line)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(out), relative_remap=True)
    print("SAVED", out)


class Builder:
    def __init__(self, assets):
        self.assets = assets
        self.materials = {}
        self.report = []

    def node(self, node, parent):
        name = node["name"] or "Entity"
        patches = node["patches"]
        mesh = self.mesh(find(patches, "bevy_mesh::components::Mesh3d"))
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        if mesh is None:
            obj.empty_display_size = 0.05
        obj.parent = parent
        place(obj, find(patches, "bevy_transform::components::transform::Transform"))
        if mesh is not None:
            obj.data.materials.append(self.material(patches, name))
        for patch in patches:
            if patch["path"] in OWN or patch["path"].startswith(MATERIAL):
                continue
            if not skein_values.insert(obj, patch):
                obj["bsn:" + patch["path"]] = emit(patch)
                self.report.append(f"{name}: {patch['path']} kept as text")
        for child in node["children"]:
            if self.submesh(obj, child):
                continue
            self.node(child, obj)
        return obj

    def submesh(self, obj, child):
        """Joins a child "<name> [i]" carrying submesh i into `obj` as material slot i."""
        if obj.type != "MESH" or child["children"] or not (child["name"] or "").startswith(obj.name + " ["):
            return False
        patches = child["patches"]
        if (find(patches, "bevy_transform::components::transform::Transform") or {}).get("fields"):
            return False
        part = bpy.data.objects.new(child["name"], self.mesh(find(patches, "bevy_mesh::components::Mesh3d")))
        bpy.context.scene.collection.objects.link(part)
        part.data.materials.append(self.material(patches, child["name"]))
        part.matrix_world = obj.matrix_world
        with bpy.context.temp_override(active_object=obj, selected_editable_objects=[obj, part]):
            bpy.ops.object.join()
        return True

    def mesh(self, value):
        if value is None:
            return None
        path = value["items"][0].split("#")[0]
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(self.assets, path))
        made = [obj for obj in bpy.data.objects if obj not in before]
        mesh = next(obj.data for obj in made if obj.type == "MESH")
        for obj in made:
            bpy.data.objects.remove(obj)
        # The model's folder (models/<name>/<name>_<i>.glb): the converter writes it back there.
        mesh.name = os.path.basename(os.path.dirname(path))
        mesh.materials.clear()
        return mesh

    def material(self, patches, name):
        patch = next((p for p in patches if p["path"].startswith(MATERIAL)), None)
        if patch is None:
            self.report.append(f"{name}: a mesh without a material")
            return None
        path = patch["value"]["items"][0]
        if path not in self.materials:
            self.materials[path] = self.new_material(path)
        return self.materials[path]

    def new_material(self, path):
        with open(os.path.join(self.assets, path), encoding="utf-8") as file:
            type_path, fields = bsn.material(file.read())
        material = bpy.data.materials.new(os.path.splitext(os.path.basename(path))[0])
        if type_path != "bevy_pbr::pbr_material::StandardMaterial":
            material["bsn_material"] = path
            self.report.append(f"{path}: {type_path} referenced by path")
            return material
        skein_values.principled(material, fields, self.assets, self.report)
        return material


def find(patches, path):
    """The value of the patch with this path; `{}` for a bare one, None when absent."""
    for patch in patches:
        if patch["path"] == path:
            return patch["value"] if patch["value"] is not None else {}
    return None


def place(obj, value):
    """A Bevy transform (Y up) as the object's local transform (Z up), the way Blender's glTF
    importer turns nodes: (x, y, z) -> (x, -z, y)."""
    fields = (value or {}).get("fields", {})
    t = vec(fields.get("translation"), "xyz", 0.0)
    r = vec(fields.get("rotation"), "xyzw", None) or [0.0, 0.0, 0.0, 1.0]
    s = vec(fields.get("scale"), "xyz", 1.0)
    obj.location = (t[0], -t[2], t[1])
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = (r[3], r[0], -r[2], r[1])
    obj.scale = (s[0], s[2], s[1])


def vec(value, axes, default):
    if value is None:
        return [default] * len(axes) if default is not None else None
    fields = value["fields"]
    return [float(fields.get(axis, 1.0 if axis == "w" else 0.0)) for axis in axes]


main()
