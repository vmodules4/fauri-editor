# A .blend -> the .glb the converter (engine/tools/asset-import, `blender` section) reads, and
# the component types Skein used beside it, without the window (the Engine Export add-on does
# the same on save):
#
#   blender --background <file.blend> --python editor/blender/export_glb.py -- <out.glb>
#
# writes <out.glb> and <out folder>/types.json (the registry stored in the .blend).

import os
import sys

import bpy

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
