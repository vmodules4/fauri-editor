# The compositor node group of ours, `Fauri Picture`: what the game does to a scene's picture
# after drawing it, done to Blender's picture the same way - the scene's fog by the depth of
# each pixel (`fog`), then bloom (`picture`). The 3D views show it (viewport compositor: Always).
#
# The group is the scene's while the scene has fog or bloom, and only if the scene has no
# compositing of the artist's own: that one is not ours to replace.

import bpy

GROUP = "Fauri Picture"
MARK = "fauri_picture"
# Farther than this is the backdrop: the game's sky takes no fog.
BACKDROP = 1.0e6


def by_id(sockets, identifier):
    """A Math or Mix node names its sockets alike for every kind of value: by identifier."""
    return next(item for item in sockets if item.identifier == identifier)


def build(tree):
    nodes, links = tree.nodes, tree.links
    nodes.clear()
    if not any(item.in_out == "OUTPUT" for item in tree.interface.items_tree):
        tree.interface.new_socket("Image", in_out="OUTPUT", socket_type="NodeSocketColor")
    # The fog reads each pixel's depth: the render gives it once the layers keep it.
    for layer in bpy.context.scene.view_layers:
        layer.use_pass_z = True
    render = nodes.new("CompositorNodeRLayers")
    render.name, render.scene = "fauri_render", bpy.context.scene
    depth = render.outputs["Depth"]

    def math(name, operation, first, second, clamp=False):
        node = nodes.new("ShaderNodeMath")
        node.name, node.operation, node.use_clamp = name, operation, clamp
        for socket, value in zip(node.inputs, (first, second)):
            if isinstance(value, (int, float)):
                socket.default_value = value
            else:
                links.new(value, socket)
        return node.outputs[0]

    def mix(name, kind):
        node = nodes.new("ShaderNodeMix")
        node.name, node.data_type = name, kind
        return node

    # 1 - exp(-(density * depth) ^ power): the exponential falloffs.
    thick = math("fauri_fog_density", "MULTIPLY", depth, 0.0)
    haze = math("fauri_fog_haze", "SUBTRACT", 1.0, math("fauri_fog_exp", "EXPONENT", math("fauri_fog_minus", "MULTIPLY", math("fauri_fog_power", "POWER", thick, 1.0), -1.0), 0.0))
    # (depth - start) / (end - start), within 0..1: the linear one.
    line = math("fauri_fog_span", "DIVIDE", math("fauri_fog_start", "SUBTRACT", depth, 0.0), 1.0, clamp=True)
    pick = mix("fauri_fog_pick", "FLOAT")
    links.new(haze, by_id(pick.inputs, "A_Float"))
    links.new(line, by_id(pick.inputs, "B_Float"))
    near = math("fauri_fog_near", "LESS_THAN", depth, BACKDROP)
    amount = math("fauri_fog_amount", "MULTIPLY", math("fauri_fog_seen", "MULTIPLY", by_id(pick.outputs, "Result_Float"), near), 0.0)
    fog = mix("fauri_fog_mix", "RGBA")
    links.new(amount, by_id(fog.inputs, "Factor_Float"))
    links.new(render.outputs["Image"], by_id(fog.inputs, "A_Color"))
    fogged = by_id(fog.outputs, "Result_Color")

    glare = nodes.new("CompositorNodeGlare")
    glare.name = "fauri_bloom"
    glare.inputs["Type"].default_value = "Bloom"
    links.new(fogged, glare.inputs["Image"])
    bloom = mix("fauri_bloom_mix", "RGBA")
    by_id(bloom.inputs, "Factor_Float").default_value = 0.0
    links.new(fogged, by_id(bloom.inputs, "A_Color"))
    out = nodes.new("NodeGroupOutput")
    links.new(by_id(bloom.outputs, "Result_Color"), out.inputs[0])
    for index, node in enumerate(nodes):
        node.location = (200 * index, 0)


def group():
    """The group, made when it is not there (or is an older build's)."""
    tree = bpy.data.node_groups.get(GROUP)
    if tree is None:
        tree = bpy.data.node_groups.new(GROUP, "CompositorNodeTree")
    if "fauri_fog_mix" not in tree.nodes or "fauri_bloom_mix" not in tree.nodes:
        build(tree)
    return tree


def ours(scene):
    return scene.compositing_node_group is not None and scene.compositing_node_group.name == GROUP


def free(scene):
    """The scene may take our group: it has none, or ours already."""
    return scene.compositing_node_group is None or ours(scene)


def views(mode):
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                area.spaces[0].shading.use_compositor = mode


def settle(scene, wanted):
    """The group is on the scene exactly while something of it is `wanted`."""
    if wanted and free(scene):
        if not ours(scene):
            scene.compositing_node_group = group()
        for layer in scene.view_layers:
            if not layer.use_pass_z:
                layer.use_pass_z = True  # the fog reads each pixel's depth
        if not scene.get(MARK):
            scene[MARK] = 1
            if not bpy.app.background:
                views("ALWAYS")
    elif not wanted:
        if ours(scene):
            scene.compositing_node_group = None
        if scene.get(MARK):
            del scene[MARK]
            if not bpy.app.background:
                views("DISABLED")
