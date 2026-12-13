# A .blend -> the .glb the converter (engine/tools/asset-import, `blender` section) reads, and
# the component types Skein used beside it:
#
#   blender --background <file.blend> --python editor/blender/export_glb.py -- <out.glb>
#
# writes <out.glb> and <out folder>/types.json (the registry stored in the .blend). Skein's
# components go to the BEVY_skein extension; custom properties (`bsn:<type path>`,
# `bsn_material`) to glTF extras.

import os
import sys

import bpy


def main():
    out = os.path.abspath(sys.argv[sys.argv.index("--") + 1])
    os.makedirs(os.path.dirname(out), exist_ok=True)
    skein = bpy.context.scene.skein_extension_properties
    skein.enabled, skein.extras, skein.extensions = True, False, True
    bpy.ops.export_scene.gltf(
        filepath=out,
        export_format="GLB",
        export_extras=True,
        export_apply=False,
        export_yup=True,
        export_cameras=False,
        export_lights=True,
        export_animations=False,
        export_skins=False,
        export_morph=False,
    )
    text = bpy.data.texts.get("skein-registry.json")
    if text is None:
        raise SystemExit("no Skein registry in this file: Fetch Type Registry with the editor open")
    with open(os.path.join(os.path.dirname(out), "types.json"), "w", encoding="utf-8") as file:
        file.write(text.as_string())
    print("EXPORTED", out)


main()
