# The engine's blocks for materials made of nodes (nodes.py): what the game's shaders can do
# and Blender has no node for, as node groups of a known name. The converter makes each into
# the engine's own code; in Blender's viewport a block shows what Blender can:
#
#   Engine Time          seconds - here the frame over 24, so it moves when Blender plays;
#   Engine Billboard     the mesh (a quad around its pivot) turned to the camera, pulled
#                        towards it by Offset and scaled by Size - here the surface as it is;
#   Engine Scene Height  the height of what lies behind the surface - here the Floor it is given.
#
# A game's file gets them linked from the game's art/looks.blend when that has them, else made
# here (Add > Group lists them). The shader looks (looks.py) take their time from the same
# Engine Time block: one clock for both ways of drawing a game's shader in Blender.

import os

import bpy

from .contract import BLOCK_BILLBOARD, BLOCK_SCENE_HEIGHT, BLOCK_TIME, FRAMES_PER_SECOND, LOOKS_LIBRARY


def group(name, inputs, output):
    tree = bpy.data.node_groups.new(name, "ShaderNodeTree")
    tree.use_fake_user = True
    tree.interface.new_socket(output[0], in_out="OUTPUT", socket_type=output[1])
    for socket, kind, default in inputs:
        made = tree.interface.new_socket(socket, in_out="INPUT", socket_type=kind)
        if default is not None:
            made.default_value = default
    given, result = tree.nodes.new("NodeGroupInput"), tree.nodes.new("NodeGroupOutput")
    result.location = (300, 0)
    return tree, given, result


NAMES = (BLOCK_TIME, BLOCK_BILLBOARD, BLOCK_SCENE_HEIGHT)


def base(name):
    """The block a node group is, by its name: a block's own copy for one material
    (`Engine Scene Height.<material>`, heights.py) is that block."""
    return next((block for block in NAMES if name.startswith(block + ".")), name)


def linked(game):
    """The blocks this file lacks that the game's looks.blend has are linked from there: a block
    improved there (how Blender shows it) is improved for every file."""
    path = os.path.join(game, *LOOKS_LIBRARY.split("/"))
    missing = [name for name in (BLOCK_TIME, BLOCK_BILLBOARD, BLOCK_SCENE_HEIGHT) if name not in bpy.data.node_groups]
    if not missing or not os.path.isfile(path):
        return
    with bpy.data.libraries.load(path, link=True, relative=True) as (source, target):
        target.node_groups = [name for name in missing if name in source.node_groups]


def ensure(game=None):
    """The blocks this file lacks are linked from the game's library, else made here."""
    if game is not None:
        linked(game)
    if BLOCK_TIME not in bpy.data.node_groups:
        tree, _, result = group(BLOCK_TIME, [], ("Seconds", "NodeSocketFloat"))
        clock = tree.nodes.new("ShaderNodeValue")
        clock.outputs[0].driver_add("default_value").driver.expression = f"frame / {FRAMES_PER_SECOND}"
        tree.links.new(clock.outputs[0], result.inputs[0])
    if BLOCK_BILLBOARD not in bpy.data.node_groups:
        tree, given, result = group(BLOCK_BILLBOARD, [("Shader", "NodeSocketShader", None), ("Offset", "NodeSocketFloat", 0.0), ("Size", "NodeSocketFloat", 1.0)], ("Shader", "NodeSocketShader"))
        tree.links.new(given.outputs["Shader"], result.inputs[0])
    if BLOCK_SCENE_HEIGHT not in bpy.data.node_groups:
        tree, given, result = group(BLOCK_SCENE_HEIGHT, [("Floor", "NodeSocketFloat", 0.0)], ("Height", "NodeSocketFloat"))
        tree.links.new(given.outputs["Floor"], result.inputs[0])
