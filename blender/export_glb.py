# A .blend -> the .glb the converter (engine/tools/asset-import, `blender` section) reads,
# without the window (the Engine Export add-on does
# the same on save):
#
#   blender --background <file.blend> --python editor/blender/export_glb.py -- <out.glb>
#
# writes <out.glb>; the component types are the game's registry.json.

import os
import sys

import bpy

sys.dont_write_bytecode = True  # no __pycache__ among the sources
sys.path.insert(0, os.path.dirname(__file__))
from engine_export import project  # noqa: E402
from engine_export.export import export  # noqa: E402

out = os.path.abspath(sys.argv[sys.argv.index("--") + 1])
place = project.find(bpy.data.filepath)
if place is None:
    raise SystemExit("this .blend is in no game folder (no import.ron above it)")
error = export(out, place.game)
if error:
    raise SystemExit(error)
print("EXPORTED", out)
