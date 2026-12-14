# The node group heights.py gives a material instead of the Engine Scene Height block: the
# view's ray is followed below the surface through the baked volume of the scene, a step at a
# time, to the first cell a surface passes through - how deep it is there is how far below the
# surface the scene lies behind it, as the game reads from the scene's depth.

import bpy

# The volume's layers, side by side in the image: this many a row (heights.LAYERS fit).
TILES = 6
# Steps along the ray, over `FAR` metres at most: a step shorter than a cell of the volume, so
# a wall a cell thin is not stepped over. A ray going down so gently that it is not below the
# scene by then has the fog at its thickest.
STEPS = 64
FAR = 1.2


class Nodes:
    """Nodes of a group being made: the methods add one and give its output."""

    def __init__(self, tree):
        self.tree, self.count = tree, 0

    def add(self, kind, values=(), **settings):
        node = self.tree.nodes.new(kind)
        for key, value in settings.items():
            setattr(node, key, value)
        for index, value in values:
            if isinstance(value, bpy.types.NodeSocket):
                self.tree.links.new(value, node.inputs[index])
            else:
                node.inputs[index].default_value = value
        self.count += 1
        node.location = (180 * (self.count % 24), -160 * (self.count // 24))
        return node

    def math(self, operation, *values):
        return self.add("ShaderNodeMath", enumerate(values), operation=operation).outputs[0]

    def vector(self, operation, *values):
        return self.add("ShaderNodeVectorMath", enumerate(values), operation=operation).outputs[0]


def group(name, image, extent, layers):
    """The material's own copy of the block, reading `image` (the volume of `extent`: x0, y0,
    width, depth, bottom, top) - its Height is the surface's height less how deep the ray went."""
    tree = bpy.data.node_groups.get(name) or bpy.data.node_groups.new(name, "ShaderNodeTree")
    tree.nodes.clear()
    tree.interface.clear()
    tree.interface.new_socket("Height", in_out="OUTPUT", socket_type="NodeSocketFloat")
    tree.interface.new_socket("Floor", in_out="INPUT", socket_type="NodeSocketFloat")
    make = Nodes(tree)
    result = make.add("NodeGroupOutput")
    make.add("NodeGroupInput")
    x0, y0, width, depth, bottom, top = extent
    layer = (top - bottom) / layers
    reach = top - bottom
    geometry = make.add("ShaderNodeNewGeometry")
    position = geometry.outputs["Position"]
    ray = make.vector("SCALE", make.vector("NORMALIZE", geometry.outputs["Incoming"]))
    ray.node.inputs["Scale"].default_value = -1.0
    steep = make.math("MAXIMUM", make.math("MULTIPLY", make.add("ShaderNodeSeparateXYZ", [(0, ray)]).outputs["Z"], -1.0), 0.05)
    along = make.math("MINIMUM", make.math("DIVIDE", reach, steep), FAR)
    found = reach
    for step in range(1, STEPS + 1):
        distance = make.math("MULTIPLY", along, step / STEPS)
        point = make.vector("MULTIPLY_ADD", ray, distance, position)
        # The point in cells: x and y over the extent (0..1), z in layers from the bottom.
        cell = make.vector("MULTIPLY_ADD", point, (1.0 / width, 1.0 / depth, 1.0 / layer), (-x0 / width, -y0 / depth, -bottom / layer))
        cell = make.vector("MINIMUM", make.vector("MAXIMUM", cell, (0.0, 0.0, -1.0)), (0.9999, 0.9999, layers - 0.0001))
        parts = make.add("ShaderNodeSeparateXYZ", [(0, cell)]).outputs
        index = make.math("FLOOR", parts["Z"])
        below = make.math("LESS_THAN", index, 0.0)
        index = make.math("MAXIMUM", index, 0.0)
        row = make.math("FLOOR", make.math("DIVIDE", index, TILES))
        column = make.math("SUBTRACT", index, make.math("MULTIPLY", row, TILES))
        tile = make.add("ShaderNodeCombineXYZ", [(0, column), (1, row)]).outputs[0]
        place = make.vector("SCALE", make.vector("ADD", tile, make.add("ShaderNodeCombineXYZ", [(0, parts["X"]), (1, parts["Y"])]).outputs[0]))
        place.node.inputs["Scale"].default_value = 1.0 / TILES
        # Blended between cells and taken as solid past a half: edges are not stair-stepped, and
        # a wall a cell thin stays as wide as a cell (wider than a step).
        read = make.add("ShaderNodeTexImage", [("Vector", place)], image=image, interpolation="Linear", extension="EXTEND")
        filled = make.math("GREATER_THAN", make.add("ShaderNodeSeparateColor", [(0, read.outputs["Color"])]).outputs["Red"], 0.5)
        solid = make.math("MAXIMUM", filled, below)
        down = make.math("MULTIPLY", distance, steep)
        found = make.math("MINIMUM", found, make.math("SUBTRACT", reach, make.math("MULTIPLY", solid, make.math("SUBTRACT", reach, down))))
    surface = make.add("ShaderNodeSeparateXYZ", [(0, position)]).outputs["Z"]
    tree.links.new(make.math("SUBTRACT", surface, found), result.inputs["Height"])
    return tree
