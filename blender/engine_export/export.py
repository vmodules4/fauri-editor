# The open .blend -> the .glb the converter reads, and Skein's component types beside it
# (types.json). Skein's components go to the BEVY_skein extension; custom properties
# (`bsn:<type path>`, `bsn_material`) to glTF extras.

import os

import bpy

from . import instances


def export(out, game):
    """Writes `out` and types.json beside it (`game`: the folder of import.ron); an error text,
    or None."""
    text = bpy.data.texts.get("skein-registry.json")
    if text is None or text.as_string().strip() in ("", "{}"):
        return "No component types in this file: open the game's editor and press Fetch Type Registry (Skein)."
    instances.mark_lights()
    error = instances.mark(game)
    if error:
        return error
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
        # Watts -> candela (W / 4pi * 683): the converter's lumens are Blender's watts x 683.
        export_import_convert_lighting_mode="SPEC",
        export_animations=False,
        export_skins=False,
        export_morph=False,
    )
    with open(os.path.join(os.path.dirname(out), "types.json"), "w", encoding="utf-8") as file:
        file.write(text.as_string())
    return None
