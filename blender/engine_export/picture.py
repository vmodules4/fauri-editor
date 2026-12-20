# What the game does to the scene's finished picture (the ScenePost component on an object of
# the scene) in Blender's viewport:
#
# * the tone curve is Blender's own View Transform (Render Properties, Color Management):
#   Standard, Filmic and AgX are the same curves in the game; ACES and Reinhard, which Blender
#   has not, show as AgX;
# * the exposure is Blender's own Exposure, in stops;
# * bloom is a Glare node (Bloom) of the compositor group of ours (`compositing`): mixed with
#   the picture as the game mixes it (no threshold), or added to it (a threshold) - near what
#   the game draws, not the same blur.
#
# The component is what the game reads; these follow it on every save and load. A scene with
# no ScenePost keeps the plain picture `look` sets once.

import bpy

from . import compositing

POST = "fauri_scene::look::ScenePost"
MARK = "fauri_bloom"
CURVES = {"Standard": "Standard", "Filmic": "Filmic", "AgX": "AgX", "Aces": "AgX", "Reinhard": "AgX"}


def curve(settings, tone):
    wanted = CURVES.get(tone, "Standard")
    if settings.view_transform != wanted:
        try:
            settings.view_transform = wanted
        except TypeError:  # this Blender's colour configuration has no such curve
            settings.view_transform = "Standard"
    if settings.look != "None":
        settings.look = "None"


def feed(tree, socket, source):
    """`socket` is fed from `source`, and from nothing else."""
    if not socket.is_linked or socket.links[0].from_socket != source:
        tree.links.new(source, socket)


def bloom(scene, strength, threshold):
    if strength <= 0.0 or not compositing.free(scene):
        if MARK in scene:
            del scene[MARK]
        strength = 0.0
        if not compositing.ours(scene):
            return
    else:
        scene[MARK] = 1
    tree = compositing.group()
    glare, mix = tree.nodes["fauri_bloom"], tree.nodes["fauri_bloom_mix"]
    fogged = compositing.by_id(tree.nodes["fauri_fog_mix"].outputs, "Result_Color")
    if threshold > 0.0 and strength > 0.0:
        # The game adds the glow of what is brighter than the threshold: the Glare node's own sum.
        values = (threshold, min(strength, 1.0), 0.0)
        first, second = glare.outputs["Image"], glare.outputs["Image"]
    else:
        # The game mixes the picture with all of it blurred, adding no light: the same mix here.
        values = (0.0, 1.0, min(strength, 1.0))
        first, second = fogged, glare.outputs["Glare"]
    feed(tree, compositing.by_id(mix.inputs, "A_Color"), first)
    feed(tree, compositing.by_id(mix.inputs, "B_Color"), second)
    for slot, value in zip((glare.inputs["Highlights Threshold"], glare.inputs["Strength"], compositing.by_id(mix.inputs, "Factor_Float")), values):
        if abs(slot.default_value - value) > 1e-6:
            slot.default_value = value


def apply(values):
    """Brings Blender's own picture settings in step with the component's `values` (None: the
    scene has none, and the bloom an earlier one set up is taken away)."""
    scene = bpy.context.scene
    if not hasattr(scene, "compositing_node_group"):
        return  # a Blender before 5.0
    if values is None:
        bloom(scene, 0.0, 0.0)
        return
    settings = scene.view_settings
    curve(settings, values.tone)
    if abs(settings.exposure - values.exposure) > 1e-6:
        settings.exposure = values.exposure
    if settings.gamma != 1.0:
        settings.gamma = 1.0
    bloom(scene, values.bloom, values.bloom_threshold)
