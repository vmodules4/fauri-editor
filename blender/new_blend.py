# A new scene or prefab to start from, without Blender's window (the hub runs it: fauri-session,
# create.rs):
#
#   blender --background --python editor/blender/new_blend.py -- <out.blend> scene|prefab <target .bsn>
#
# * a scene: a floor, a cube, a point lamp and the scene's lighting (`RenderSettings` with
#   the engine's SceneLighting: ambient light), so the first look in the editor shows something
#   lit; the meshes and materials are named after the file (`<name>_cube`);
# * a prefab: a collection named as the file that carries the prefab's file (`bsn_prefab`; a
#   scene links this collection to place the prefab) with one root object and a cube below it.
#
# The game's component types are loaded (registry.json), so Skein lists them when the file
# opens. Prints CREATED <out.blend>.

import os
import sys

import bpy

sys.dont_write_bytecode = True  # no __pycache__ among the sources
sys.path.insert(0, os.path.dirname(__file__))
from engine_export import look, project, registry  # noqa: E402

out, kind, target = sys.argv[sys.argv.index("--") + 1:][:3]
out = os.path.abspath(out)
name = os.path.splitext(os.path.basename(out))[0]

bpy.ops.wm.read_homefile(use_empty=True)
scene = bpy.context.scene


def material(label, color):
    made = bpy.data.materials.new(label)
    made.use_nodes = True
    made.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*color, 1.0)
    made.diffuse_color = (*color, 1.0)
    return made


def box(label, size, location, color, collection, parent=None):
    bpy.ops.mesh.primitive_cube_add(size=1.0)
    obj = bpy.context.object
    # The game's meshes and materials are files by name: these carry the file's name, so two new
    # files do not share them.
    obj.name, obj.data.name = label, f"{name}_{label.lower()}"
    obj.scale, obj.location = size, location
    obj.data.materials.append(material(f"{name}_{label.lower()}", color))
    for used in list(obj.users_collection):
        used.objects.unlink(obj)
    collection.objects.link(obj)
    obj.parent = parent
    return obj


if kind == "prefab":
    collection = bpy.data.collections.new(name)
    collection["bsn_prefab"] = target
    scene.collection.children.link(collection)
    root = bpy.data.objects.new(name, None)
    collection.objects.link(root)
    box("Cube", (0.5, 0.5, 0.5), (0.0, 0.0, 0.25), (0.8, 0.45, 0.2), collection, root)
else:
    box("Floor", (6.0, 6.0, 0.1), (0.0, 0.0, -0.05), (0.35, 0.36, 0.38), scene.collection)
    box("Cube", (1.0, 1.0, 1.0), (0.0, 0.0, 0.5), (0.8, 0.45, 0.2), scene.collection)
    lamp = bpy.data.lights.new("Lamp", "POINT")
    lamp.energy = 100.0  # watts = lumens in the game, whose lamps are of this order
    lamp.use_custom_distance, lamp.cutoff_distance = True, 20.0
    holder = bpy.data.objects.new("Lamp", lamp)
    holder.location = (2.0, -2.0, 3.0)
    scene.collection.objects.link(holder)

LIGHTING = "fauri_scene::data::SceneLighting"
game = project.game_of(out)
if game and hasattr(bpy.context.window_manager, "skein") and registry.sync(game) is None and kind != "prefab":
    # The scene's own light that is no lamp (ambient, sky): the engine lights a scene that
    # carries it as the game does.
    import skein_values  # noqa: E402
    if skein_values.is_component(skein_values.registry(), LIGHTING):
        settings = bpy.data.objects.new("RenderSettings", None)
        scene.collection.objects.link(settings)
        lighting = getattr(skein_values.add(settings, LIGHTING), skein_values.hashed(LIGHTING))
        lighting.ambient.red, lighting.ambient.green, lighting.ambient.blue, lighting.ambient.alpha = 0.3, 0.3, 0.36, 1.0
        lighting.sky_brightness = 1.0
look.apply()
bpy.ops.wm.save_as_mainfile(filepath=out)
print("CREATED", out)
