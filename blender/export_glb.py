# A .blend -> the .glb the converter (editor/tools/asset-import, `blender` section) reads,
# without the window (the Engine Export add-on does
# the same on save):
#
#   blender --background <file.blend> --python editor/blender/export_glb.py -- <out.glb>
#
# writes <out.glb>; the component types are the game's registry.json. It prints the .blend
# files this one links (LINK <file>), then EXPORTED <out.glb>. The session runs it for a source
# nobody has open (`fauri import`, the hub).

import os
import sys

import bpy

sys.dont_write_bytecode = True  # no __pycache__ among the sources
sys.path.insert(0, os.path.dirname(__file__))
from engine_export import project  # noqa: E402
from engine_export.export import export  # noqa: E402

from engine_export import instances  # noqa: E402

out = os.path.abspath(sys.argv[sys.argv.index("--") + 1])
place = project.find(bpy.data.filepath)
if place is None:
    raise SystemExit("this .blend is in no game folder (no project.ron above it)")
if isinstance(place, str):
    raise SystemExit(place)
place.glb = out
error = export(place)
if error:
    raise SystemExit(error)
for link in instances.links():
    print("LINK", os.path.abspath(link))
print("EXPORTED", out)
