# A scene or prefab file (.bsn) -> a .blend, for moving the engine's scenes into Blender:
#
#   blender --background --python editor/blender/import_bsn.py -- <assets dir> <file.bsn> <out.blend>
#
# The component types are the game's registry.json (the .blend must be in the game's folder).
#
# * each entity -> an object (an empty without a mesh), Bevy's Y-up turned into Blender's Z-up;
# * Mesh3d -> the mesh of its .glb; a child "<name> [i]" with the i-th submesh is joined back
#   into its parent as material slot i (the converter splits it again);
# * StandardMaterial files -> Principled materials named as the file, textures from the assets;
#   ShaderMaterial files -> a material with the shader's Skein component (`shader::<stem>`, the
#   types the editor lists); other material files are referenced by path (`bsn_material`);
# * PointLight / SpotLight / DirectionalLight -> a Blender light (lumens / 683 = watts, as the
#   glTF export turns them back);
# * components Skein edits -> Skein components; others (lists, maps, the game's assets) are kept
#   as BSN text in custom properties `bsn:<type path>`, exported as glTF extras;
# * Transform, Visibility::Inherited, Children, Prefab and PrefabEntityId are the converter's;
# * a name Blender has to change (a .blend's names are unique) is kept as `bsn_name`.

import os
import sys

import bpy

sys.dont_write_bytecode = True  # no __pycache__ among the sources
sys.path.insert(0, os.path.dirname(__file__))
import bsn  # noqa: E402
from bsn_emit import emit  # noqa: E402
import lights  # noqa: E402
import prefabs  # noqa: E402
from transforms import place  # noqa: E402
from engine_export import project, registry  # noqa: E402
import principled  # noqa: E402
import skein_values  # noqa: E402

OWN = (
    "bevy_transform::components::transform::Transform",
    "bevy_camera::visibility::Visibility::Inherited",
    "jackdaw::prefab::components::Prefab",
    "jackdaw::prefab::components::PrefabEntityId",
    "bevy_mesh::components::Mesh3d",
)
MATERIAL = "bevy_pbr::mesh_material::MeshMaterial3d<"
MESH = "bevy_mesh::components::Mesh3d"


def main():
    assets, source, out = sys.argv[sys.argv.index("--") + 1:][:3]
    assets = os.path.abspath(assets)
    place = project.find(os.path.abspath(out))
    if place is None or isinstance(place, str):
        raise SystemExit(place or "the .blend is in no game folder (no project.ron above it)")
    error = registry.sync(place.game)
    if error:
        raise SystemExit(error)
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    with open(os.path.join(assets, source), encoding="utf-8") as file:
        roots = bsn.parse(file.read())
    builder = Builder(assets, prefabs.collection_for(roots, source), place.targets)
    for root in roots:
        builder.node(root, None)
    for line in builder.report:
        print("note", line)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(out), relative_remap=True)
    print("SAVED", out)


class Builder:
    def __init__(self, assets, collection, targets):
        self.assets = assets
        self.collection = collection
        self.materials = {}
        self.meshes = {}
        self.report = []
        self.instances = prefabs.Instances(targets, self.report)

    def node(self, node, parent):
        name = node["name"] or "Entity"
        patches = node["patches"]
        if find(patches, prefabs.ISA) is not None:
            obj = self.instances.make(node, name)
            if obj is not None:
                keep_name(obj, name)
                self.collection.objects.link(obj)
                obj.parent = parent
                self.components(obj, patches, name)
                return obj
        parts = [(patches, name)] if find(patches, MESH) is not None else []
        children = []
        # Under an instance kept as text: the places of inherited entities, not entities.
        own = [c for c in node["children"] if not (find(patches, prefabs.ISA) is not None and prefabs.skeleton(c))]
        for child in own:
            if parts and is_submesh(name, child):
                parts.append((child["patches"], child["name"]))
            else:
                children.append(child)
        light = lights.light(patches, name)
        data = self.mesh([find(p, MESH) for p, _ in parts]) if parts else light
        obj = bpy.data.objects.new(name, data)
        keep_name(obj, name)
        self.collection.objects.link(obj)
        if data is None:
            obj.empty_display_size = 0.05
        obj.parent = parent
        place(obj, find(patches, "bevy_transform::components::transform::Transform"), light is not None)
        if parts:
            self.paint(obj, [self.material(p, n) for p, n in parts])
        if parts and light is not None:
            self.report.append(f"{name}: a light on a mesh left out")
        self.components(obj, patches, name)
        for child in children:
            self.node(child, obj)
        return obj

    def components(self, obj, patches, name):
        """The components that are no transform, mesh, material or light: Skein's, or text."""
        for patch in patches:
            if patch["path"] in OWN or patch["path"].startswith(MATERIAL) or patch["path"] in lights.LIGHTS:
                continue
            if patch["path"] == prefabs.ISA and obj.instance_type == "COLLECTION":
                continue
            if not skein_values.insert(obj, patch):
                obj["bsn:" + patch["path"]] = emit(patch)
                self.report.append(f"{name}: {patch['path']} kept as text")

    def mesh(self, values):
        """The mesh of these .glb parts (one per submesh), made once and shared."""
        paths = tuple(value["items"][0].split("#")[0] for value in values)
        if paths in self.meshes:
            return self.meshes[paths]
        objects = []
        for index, path in enumerate(paths):
            before = set(bpy.data.objects)
            bpy.ops.import_scene.gltf(filepath=os.path.join(self.assets, path))
            made = [obj for obj in bpy.data.objects if obj not in before]
            keep = next(obj for obj in made if obj.type == "MESH")
            for obj in made:
                if obj is not keep:
                    bpy.data.objects.remove(obj)
            keep.data.materials.clear()
            # One slot per part, so joined parts keep their own material slot.
            keep.data.materials.append(bpy.data.materials.get(f"slot {index}") or bpy.data.materials.new(f"slot {index}"))
            objects.append(keep)
        if len(objects) > 1:
            with bpy.context.temp_override(active_object=objects[0], selected_editable_objects=objects):
                bpy.ops.object.join()
        mesh = objects[0].data
        bpy.data.objects.remove(objects[0])
        # The model's folder (models/<name>/<name>_<i>.glb): the converter writes it back there.
        mesh.name = os.path.basename(os.path.dirname(paths[0]))
        # The files it is written back to, one per part (`;`-separated: no string lists here).
        mesh["bsn_mesh"] = ";".join(paths)
        self.meshes[paths] = mesh
        return mesh

    def paint(self, obj, materials):
        """Slot i gets material i: on the mesh the first time, on the object when a shared mesh
        already carries others."""
        mesh = obj.data
        for index, material in enumerate(materials[:len(mesh.materials)]):
            current = mesh.materials[index]
            if current is None or current.name.startswith("slot "):
                mesh.materials[index] = material
            elif current != material:
                obj.material_slots[index].link = "OBJECT"
                obj.material_slots[index].material = material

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
        if type_path == "bevy_pbr::pbr_material::StandardMaterial":
            principled.build(material, fields, self.assets, self.report)
        elif not skein_values.shader_material(material, fields):
            material["bsn_material"] = path
            self.report.append(f"{path}: {type_path} referenced by path")
        return material


def keep_name(obj, name):
    """Names are unique in a .blend (a second `Candle_Glow` becomes `Candle_Glow.001`): the
    entity's own name, when Blender changed it, goes along as `bsn_name` (glTF extras)."""
    if obj.name != name:
        obj["bsn_name"] = name


def is_submesh(name, child):
    """A child "<name> [i]" carrying submesh i: no transform of its own, no children."""
    patches = child["patches"]
    return (child["name"] or "").startswith(name + " [") and not child["children"] and find(patches, MESH) is not None \
        and not (find(patches, "bevy_transform::components::transform::Transform") or {}).get("fields")


def find(patches, path):
    """The value of the patch with this path; `{}` for a bare one, None when absent."""
    for patch in patches:
        if patch["path"] == path:
            return patch["value"] if patch["value"] is not None else {}
    return None


main()
