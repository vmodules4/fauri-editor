# A .blend -> the .glb the converter (engine/tools/asset-import, `blender` section) reads, and
# the component types Skein used beside it, without the window (the Engine Export add-on does
# the same on save):
#
#   blender --background <file.blend> --python editor/blender/export_glb.py -- <out.glb>
#
# writes <out.glb> and <out folder>/types.json (the registry stored in the .blend).

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "engine_export"))
from export import export  # noqa: E402

out = os.path.abspath(sys.argv[sys.argv.index("--") + 1])
error = export(out)
if error:
    raise SystemExit(error)
print("EXPORTED", out)
