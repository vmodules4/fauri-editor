# The open .blend -> the .glb the converter reads. Skein's components go to the BEVY_skein
# extension; custom properties (`bsn:<type path>`, `bsn_material`) to glTF extras, among them
# the nodes of the materials that are made of nodes (`nodes`). The types are the game's
# registry.json (`registry`): a component it no longer holds stops the export.

import os

import bpy

from . import ids, instances, nodes, registry


def export(place):
    """Writes the export of the open file (`place`: project.find's); an error text, or None."""
    out = place.glb
    error = registry.sync(place.game)
    if error:
        return error
    lost = registry.stale()
    if lost:
        more = [f"... and {len(lost) - 8} more"] if len(lost) > 8 else []
        return "\n".join(["The game's types changed (renamed or removed in the code); fix these components:"] + lost[:8] + more)
    ids.assign()
    nodes.write(place.game)
    instances.mark_lights()
    error = instances.mark(place.targets)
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
        # Watts -> candela as W / 4pi, a sun's strength as its lux: the engine's lumens are
        # Blender's watts. With the engine's exposure of 1 a lamp then lights a surface there
        # as it does in Blender's own render (`look`).
        export_import_convert_lighting_mode="COMPAT",
        export_animations=False,
        export_skins=False,
        export_morph=False,
    )
    return None
