# The scene's look in Blender (engine_export/fog.py, picture.py, compositing.py) and what a
# material carries both ways (principled.py, Blender's own glTF export), without a window:
#
# * the fog a SceneFog component asks for is mixed in by the compositor: a lit wall 20 m away
#   then shows what the game's formula gives for each falloff, starting from the wall's own
#   colour (the lamps lose no light to the fog), and the backdrop keeps its own; taking the
#   component away takes the compositor group off the scene;
# * a ScenePost component sets Blender's own View Transform and Exposure and a Bloom glare of
#   the same group, mixed in or added as the game does;
# * a material file's normal map comes into Blender as a Normal Map node, and a material with
#   a normal map and a Color Attribute leaves in the export as `normalTexture` and `COLOR_0`.
#
#   set BLENDER=D:/Tools/fauri-hub/blender-5.2.5-windows-x64/blender.exe
#   python blender/tests/test_look.py
#
# BLENDER must name a Blender nobody works in. Nothing outside a temporary folder is written.

import os
import shutil
import subprocess
import sys
import tempfile

SCRIPTS = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))

INSIDE = r"""
import json, math, os, struct, sys
from types import SimpleNamespace as Values
import bpy
sys.dont_write_bytecode = True
scripts, folder = sys.argv[sys.argv.index("--") + 1:]
sys.path.insert(0, scripts)
from engine_export import compositing, fog, picture
import principled

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "BLENDER_EEVEE"
scene.view_settings.view_transform = "Standard"
scene.render.resolution_x, scene.render.resolution_y = 120, 80
scene.render.image_settings.file_format = "OPEN_EXR"
camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
scene.collection.objects.link(camera)
scene.camera, camera.data.clip_end = camera, 1000.0
camera.rotation_euler = (math.radians(90.0), 0.0, 0.0)
white = bpy.data.materials.new("white")
white.use_nodes = True
bpy.ops.mesh.primitive_plane_add(size=6.0, location=(0.0, 20.0, 0.0), rotation=(math.radians(90.0), 0.0, 0.0))
wall = bpy.context.object
wall.data.materials.append(white)
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.rotation_euler = 2.0, (math.radians(70.0), 0.0, 0.0)
scene.collection.objects.link(sun)

def settle():
    compositing.settle(scene, bool(scene.get(fog.MARK) or scene.get(picture.MARK)))

def shot():
    # The picture's middle (the wall) and its corner (the backdrop).
    out = os.path.join(folder, "fog.exr")
    scene.render.filepath = out
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(out, check_existing=False)
    width, height = image.size
    pixels = image.pixels[:]
    bpy.data.images.remove(image)
    at = lambda x, y: list(pixels[(y * width + x) * 4:(y * width + x) * 4 + 3])
    return at(width // 2, height // 2), at(2, height - 3)

def near(got, wanted, by=0.03):
    return all(abs(a - b) < by for a, b in zip(got, wanted))

# Fog: each falloff gives the game's share of the fog's colour over the wall as the lamp lit it.
lit, backdrop = shot()
assert lit[0] > 0.3, lit
colour = (0.2, 0.5, 0.9)
def foggy(falloff, density, start, end, share, alpha=1.0):
    fog.apply(Values(falloff=falloff, density=density, start=start, end=end, color=Values(red=colour[0], green=colour[1], blue=colour[2], alpha=alpha)))
    settle()
    assert scene.compositing_node_group is not None and scene.compositing_node_group.name == compositing.GROUP
    middle, corner = shot()
    wanted = [a * (1.0 - share * alpha) + c * share * alpha for a, c in zip(lit, colour)]
    assert near(middle, wanted), (falloff, middle, wanted)
    assert near(corner, backdrop), (falloff, corner, backdrop)
foggy("Exponential", 0.05, 0.0, 0.0, 1.0 - math.exp(-0.05 * 20.0))
foggy("ExponentialSquared", 0.04, 0.0, 0.0, 1.0 - math.exp(-(0.04 * 20.0) ** 2))
foggy("Linear", 0.0, 5.0, 60.0, 15.0 / 55.0, alpha=0.5)
fog.apply(None)
settle()
assert scene.compositing_node_group is None and fog.MARK not in scene
assert near(shot()[0], lit, 0.01)

# The picture: Blender's own settings and a Bloom glare of the compositor.
picture.apply(Values(tone="Filmic", exposure=1.0, bloom=0.3, bloom_threshold=1.0, fxaa=True))
settle()
assert scene.view_settings.view_transform == "Filmic" and scene.view_settings.exposure == 1.0, scene.view_settings.view_transform
group = scene.compositing_node_group
assert group is not None and group.name == compositing.GROUP
glare, mix = group.nodes["fauri_bloom"], group.nodes["fauri_bloom_mix"]
slot = lambda name: compositing.by_id(mix.inputs, name)
assert glare.inputs["Type"].default_value == "Bloom" and abs(glare.inputs["Strength"].default_value - 0.3) < 1e-6
assert glare.inputs["Image"].is_linked and group.nodes["Group Output"].inputs[0].is_linked
# A threshold: the glow is added (the Glare node's own sum); none: mixed in, no light added.
assert slot("A_Color").links[0].from_socket == glare.outputs["Image"] and slot("Factor_Float").default_value == 0.0
picture.apply(Values(tone="Aces", exposure=0.0, bloom=0.0, bloom_threshold=0.0, fxaa=False))
settle()
assert scene.view_settings.view_transform == "AgX" and scene.compositing_node_group is None
picture.apply(Values(tone="Standard", exposure=0.0, bloom=0.5, bloom_threshold=0.0, fxaa=False))
settle()
assert slot("A_Color").links[0].from_node.name == "fauri_fog_mix" and slot("B_Color").links[0].from_socket.identifier == "Glare"
assert abs(slot("Factor_Float").default_value - 0.5) < 1e-6 and glare.inputs["Strength"].default_value == 1.0
picture.apply(None)
settle()
assert scene.compositing_node_group is None

# A material file's normal map in Blender, and a normal-mapped, coloured mesh in the export.
os.makedirs(os.path.join(folder, "textures"))
image = bpy.data.images.new("bumps", 4, 4)
image.pixels = [0.5, 0.5, 1.0, 1.0] * 16
image.filepath_raw, image.file_format = os.path.join(folder, "textures", "bumps.png"), "PNG"
image.save()
report = []
material = bpy.data.materials.new("mapped")
principled.build(material, {"normal_map_texture": "textures/bumps.png", "perceptual_roughness": 0.4}, folder, report)
assert report == [], report
bsdf = material.node_tree.nodes["Principled BSDF"]
bump = bsdf.inputs["Normal"].links[0].from_node
assert bump.type == "NORMAL_MAP" and bump.inputs["Color"].links[0].from_node.image.colorspace_settings.name == "Non-Color"
paint = material.node_tree.nodes.new("ShaderNodeVertexColor")
paint.layer_name = "Color"
material.node_tree.links.new(paint.outputs["Color"], bsdf.inputs["Base Color"])
bpy.ops.mesh.primitive_plane_add(size=2.0)
plane = bpy.context.object
plane.data.materials.append(material)
plane.data.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
out = os.path.join(folder, "mapped.glb")
bpy.ops.object.select_all(action="DESELECT")
plane.select_set(True)
bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", use_selection=True, export_yup=True)
with open(out, "rb") as file:
    data = file.read()
length = struct.unpack("<I", data[12:16])[0]
gltf = json.loads(data[20:20 + length])
assert "normalTexture" in gltf["materials"][0], gltf["materials"][0]
attributes = gltf["meshes"][0]["primitives"][0]["attributes"]
assert "COLOR_0" in attributes and "TANGENT" not in attributes, attributes
print("LOOK OK")
"""


def main():
    blender = os.environ.get("BLENDER")
    if not blender or not os.path.isfile(blender):
        sys.exit("set BLENDER to a blender executable nobody works in")
    folder = tempfile.mkdtemp(prefix="fauri-look-")
    try:
        script = os.path.join(folder, "inside.py")
        with open(script, "w", encoding="utf-8") as file:
            file.write(INSIDE)
        done = subprocess.run([blender, "--background", "--factory-startup", "-noaudio", "--python-exit-code", "1", "--python", script, "--", SCRIPTS, folder], capture_output=True, text=True)
        if done.returncode != 0 or "LOOK OK" not in done.stdout:
            sys.exit(done.stdout[-3000:] + done.stderr[-3000:])
        print("ok: fog, picture, normal map and colours")
    finally:
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main()
