# The scene's fog (the SceneFog component on an object of the scene) in Blender's picture: mixed
# in by the compositor from each pixel's depth, with the game's own formulas -
# `1 - exp(-density * d)`, `1 - exp(-(density * d)^2)`, or linear from `start` to `end` - and,
# as in the game, not over the backdrop. (A volume of the world would be the natural way, but
# it takes the lamps' light away too, which the game's fog does not.)
#
# One difference is left: Blender's depth is measured straight ahead, the game's distance from
# the eye, so towards the edges of a wide view Blender shows slightly less fog.

import bpy

from . import compositing

FOG = "fauri_scene::look::SceneFog"
MARK = "fauri_fog"


def put(socket, value):
    current = socket.default_value
    if (tuple(current) if hasattr(current, "__len__") else current) != value:
        socket.default_value = value


def apply(values):
    """Brings the picture's fog in step with the component's `values` (None: the scene has none)."""
    scene = bpy.context.scene
    if not hasattr(scene, "compositing_node_group"):
        return  # a Blender before 5.0
    if values is None or not compositing.free(scene):
        if MARK in scene:
            del scene[MARK]
            if compositing.ours(scene):
                put(scene.compositing_node_group.nodes["fauri_fog_amount"].inputs[1], 0.0)
        return
    nodes = compositing.group().nodes
    linear = values.falloff == "Linear"
    put(nodes["fauri_fog_density"].inputs[1], max(values.density, 0.0))
    put(nodes["fauri_fog_power"].inputs[1], 2.0 if values.falloff == "ExponentialSquared" else 1.0)
    put(nodes["fauri_fog_start"].inputs[1], values.start)
    put(nodes["fauri_fog_span"].inputs[1], max(values.end - values.start, 0.0001))
    put(compositing.by_id(nodes["fauri_fog_pick"].inputs, "Factor_Float"), 1.0 if linear else 0.0)
    put(nodes["fauri_fog_amount"].inputs[1], min(max(values.color.alpha, 0.0), 1.0))
    put(compositing.by_id(nodes["fauri_fog_mix"].inputs, "B_Color"), (values.color.red, values.color.green, values.color.blue, 1.0))
    scene[MARK] = 1
