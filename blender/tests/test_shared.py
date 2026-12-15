# The game's shared materials (engine_export/shared.py), without a window: two .blend files of
# a game made in a temporary folder, each with its own copy of one material that differs (as
# when a person changed it in one), shared one after the other (share_materials.py) - the
# first copy goes into art/materials.blend, the second file drops its own and links it. Then
# both link the one material, the library keeps it as an asset with its nodes, and a file says
# it depends on the library (`instances.links`, the session's LINK); the fog's stand-in for
# Blender's view leaves the file with the link only (overrides.py).
#
#   set BLENDER=D:/Tools/fauri-hub/blender-5.2.5-windows-x64/blender.exe
#   python editor/blender/tests/test_shared.py
#
# BLENDER must name a Blender nobody works in (its add-ons are this repository's). Nothing outside
# the temporary folder is written.

import os
import shutil
import subprocess
import sys
import tempfile

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
SCRIPTS = os.path.join(REPO, "editor", "blender")

MAKE = r"""
import bpy, sys
out, roughness = sys.argv[sys.argv.index("--") + 1:]
bpy.ops.wm.read_homefile(use_empty=True)
material = bpy.data.materials.new("paint")
material.use_nodes = True
material.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = float(roughness)
fog = bpy.data.materials.new("fog")
fog.use_nodes = True
tree = fog.node_tree
height = bpy.data.node_groups.new("Engine Scene Height", "ShaderNodeTree")
height.interface.new_socket("Floor", in_out="INPUT", socket_type="NodeSocketFloat")
height.interface.new_socket("Height", in_out="OUTPUT", socket_type="NodeSocketFloat")
block = tree.nodes.new("ShaderNodeGroup")
block.name, block.node_tree = "height", height
clear = tree.nodes.new("ShaderNodeBsdfTransparent")
tree.nodes.remove(tree.nodes["Principled BSDF"])
tree.links.new(clear.outputs[0], tree.nodes["Material Output"].inputs["Surface"])
tree.links.new(block.outputs[0], clear.inputs[0])
for name, used in (("floor", material), ("mist", fog)):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)], [], [(0, 1, 2, 3)])
    mesh.materials.append(used)
    obj = bpy.data.objects.new(name, mesh)
    obj.location.z = 0.0 if name == "floor" else 0.3
    bpy.context.scene.collection.objects.link(obj)
bpy.ops.wm.save_as_mainfile(filepath=out)
"""

PROBE = r"""
import bpy, sys
sys.path.insert(0, sys.argv[sys.argv.index("--") + 1])
from engine_export import heights, instances, overrides
for material in bpy.data.materials:
    if material.name in ("paint", "fog"):
        print("PROBE material", material.name, material.library is not None)
print("PROBE links", [link.replace("\\", "/").split("/")[-1] for link in instances.links()])
heights.bake(force=True)
print("PROBE stand-in", any(m.override_library is not None and m.name == "fog" for m in bpy.data.materials))
overrides.lift()
print("PROBE lifted", not any(m.override_library is not None for m in bpy.data.materials))
"""

LIBRARY = r"""
import bpy
for material in bpy.data.materials:
    roughness = material.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value if material.name == "paint" else None
    groups = [node.node_tree.name for node in material.node_tree.nodes if node.type == "GROUP"]
    print("PROBE library", material.name, material.asset_data is not None, material.use_fake_user, "fauri_nodes" in material, roughness, groups)
print("PROBE images", sorted(image.name for image in bpy.data.images))
"""


def blender(blender_exe, *args):
    done = subprocess.run([blender_exe, "--background", "--python-exit-code", "1", *args], capture_output=True, text=True)
    lines = done.stdout + done.stderr
    if done.returncode != 0:
        raise SystemExit("Blender failed:\n" + lines[-2000:])
    return [line[6:] for line in lines.splitlines() if line.startswith("PROBE ")] + [line for line in lines.splitlines() if line.startswith("SHARED ")]


def main():
    exe = os.environ.get("BLENDER")
    if not exe or not os.path.isfile(exe):
        raise SystemExit("set BLENDER to a Blender nobody works in")
    folder = tempfile.mkdtemp(prefix="fauri-shared-")
    try:
        art = os.path.join(folder, "art")
        os.makedirs(art)
        open(os.path.join(folder, "project.ron"), "w").write('(name: "shared")')
        script = os.path.join(folder, "probe.py")
        for name, roughness in (("room", "0.25"), ("hall", "0.75")):
            open(script, "w").write(MAKE)
            blender(exe, "--factory-startup", "--python", script, "--", os.path.join(art, name + ".blend"), roughness)
        for name in ("room", "hall"):
            said = blender(exe, os.path.join(art, name + ".blend"), "--python", os.path.join(SCRIPTS, "share_materials.py"), "--", "paint", "fog")
            assert said == ["SHARED fog", "SHARED paint"], said
        open(script, "w").write(LIBRARY)
        said = blender(exe, "--factory-startup", os.path.join(art, "materials.blend"), "--python", script)
        assert said[:2] == ["library fog True True True None ['Engine Scene Height']", "library paint True True False 0.25 []"], said
        assert said[2] == "images []", said
        for name in ("room", "hall"):
            open(script, "w").write(PROBE)
            said = blender(exe, "--factory-startup", os.path.join(art, name + ".blend"), "--python", script, "--", SCRIPTS)
            assert said == ["material fog True", "material paint True", "links ['materials.blend']", "stand-in True", "lifted True"], said
        assert not [file for file in os.listdir(art) if file.endswith(".blend1")]
        print("shared materials: ok")
    finally:
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    sys.dont_write_bytecode = True
    main()
