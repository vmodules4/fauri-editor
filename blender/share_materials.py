# Moves materials of a .blend into its game's shared materials (art/materials.blend) and links
# them back, as the Engine panel's Share does, without the window:
#
#   blender --background <file.blend> --python editor/blender/share_materials.py -- <material>...
#
# A material the library has already gives way to the library's (this file's copy is dropped),
# so run it on the file whose copy is to be kept first. The file is saved; prints SHARED <name>.

import os
import sys

import bpy

sys.dont_write_bytecode = True  # no __pycache__ among the sources
sys.path.insert(0, os.path.dirname(__file__))
from engine_export import project, shared  # noqa: E402

names = sys.argv[sys.argv.index("--") + 1:]
bpy.context.preferences.filepaths.save_version = 0  # no <file>.blend1 beside it
game = project.game_of(bpy.data.filepath)
if game is None:
    raise SystemExit("this .blend is in no game folder (no project.ron above it)")
own = [material for material in bpy.data.materials if material.name in names and material.library is None]
missing = sorted(set(names) - {material.name for material in own})
if missing:
    print("NOT HERE", ", ".join(missing))
error = shared.share(own, game) if own else None
if error:
    raise SystemExit(error)
# What only the dropped copies used (their images, the view's baked copies of blocks) goes.
bpy.data.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
bpy.ops.wm.save_mainfile(compress=True)
for material in bpy.data.materials:
    if material.library is not None and material.name in names:
        print("SHARED", material.name)
