# The engine's blocks for materials made of nodes (nodes.py): what the game's shaders can do
# and Blender has no node for, as node groups of a known name. The converter makes each into
# the engine's own code; in Blender's viewport a block shows what Blender can:
#
#   Engine Time          seconds - here the frame over 24, so it moves when Blender plays;
#   Engine Billboard     the mesh (a quad around its pivot) turned to the camera, pulled
#                        towards it by Offset and scaled by Size - here the surface as it is;
#   Engine Scene Height  the height of what lies behind the surface - here the Floor it is given.
#
# They are made in a game's file when it has none (Add > Group lists them).

import bpy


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


def ensure():
    """The blocks this file lacks are made."""
    if "Engine Time" not in bpy.data.node_groups:
        tree, _, result = group("Engine Time", [], ("Seconds", "NodeSocketFloat"))
        clock = tree.nodes.new("ShaderNodeValue")
        clock.outputs[0].driver_add("default_value").driver.expression = "frame / 24"
        tree.links.new(clock.outputs[0], result.inputs[0])
    if "Engine Billboard" not in bpy.data.node_groups:
        tree, given, result = group("Engine Billboard", [("Shader", "NodeSocketShader", None), ("Offset", "NodeSocketFloat", 0.0), ("Size", "NodeSocketFloat", 1.0)], ("Shader", "NodeSocketShader"))
        tree.links.new(given.outputs["Shader"], result.inputs[0])
    if "Engine Scene Height" not in bpy.data.node_groups:
        tree, given, result = group("Engine Scene Height", [("Floor", "NodeSocketFloat", 0.0)], ("Height", "NodeSocketFloat"))
        tree.links.new(given.outputs["Floor"], result.inputs[0])
