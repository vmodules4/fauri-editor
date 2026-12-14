# Bevy lights (parsed BSN, bsn.py) as Blender lights, the way the glTF export turns them back.

import bpy

from principled import color

LIGHTS = ("bevy_light::point_light::PointLight", "bevy_light::spot_light::SpotLight", "bevy_light::directional_light::DirectionalLight")
# The export turns watts into candela as W / 4pi (a sun's strength into its lux); the converter
# turns candela into lumens (x 4pi): the engine's lumens are Blender's watts, and with the
# engine's exposure of 1 a lamp lights alike in both.
LUMENS_PER_WATT = 1.0


def light(patches, name):
    """A Blender light for the entity's Bevy light, or None."""
    patch = next((p for p in patches if p["path"] in LIGHTS), None)
    if patch is None:
        return None
    fields = (patch["value"] or {}).get("fields", {})
    kind = {"PointLight": "POINT", "SpotLight": "SPOT", "DirectionalLight": "SUN"}[patch["path"].rsplit("::", 1)[-1]]
    data = bpy.data.lights.new(name, kind)
    rgba = color(fields.get("color"), [1.0, 1.0, 1.0, 1.0])
    data.color = rgba[:3]
    # glTF lights carry no shadows: Blender's Shadow box goes over as `bsn_shadows` (export).
    data.use_shadow = bool(fields.get("shadow_maps_enabled", False))
    if kind == "SUN":
        data.energy = float(fields.get("illuminance", 100000.0)) / LUMENS_PER_WATT
    else:
        data.energy = float(fields.get("intensity", 1000000.0)) / LUMENS_PER_WATT
        data.use_custom_distance = True
        data.cutoff_distance = float(fields.get("range", 20.0))
        data.shadow_soft_size = float(fields.get("radius", 0.0))
    if kind == "SPOT":
        outer = float(fields.get("outer_angle", 0.7853981633974483))
        inner = float(fields.get("inner_angle", 0.0))
        data.spot_size = 2.0 * outer
        data.spot_blend = 1.0 - inner / outer if outer > 0 else 0.0
    return data
