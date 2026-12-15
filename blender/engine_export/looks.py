# How a material with one of the game's own shaders shows in Blender's viewport. The shader is
# the engine's (a .wgsl file); Blender cannot run it, so each shader has a look: Blender nodes
# that draw, as near as nodes can, what the shader draws.
#
# A look is a node group of the game's `art/looks.blend`, named as the shader's type
# (`shader::ground_fog`); made and changed there, in Blender's own node editor, and linked into
# the files that use the shader. Its first output is the surface. Its inputs take, by name:
#
#   <parameter>       the shader's parameter: a number, a colour or a vector;
#   <parameter>.w     one component of it (x, y, z, w);
#   texture0          the colour of the material's texture in that slot; `texture0.a`: its alpha;
#   time              seconds (the frame over 24): scrolling and flicker move when Blender plays.
#
# A group `shader::ground_fog.texture0` (optional) gives the coordinates slot 0 is sampled at,
# from the same inputs; without it the slot is sampled by the mesh's UV.
#
# A shader with no look gets a plain one: its `color` (or `tint`) times its first texture,
# unlit, blended as the material's state says.
#
# The values are the Skein component's (`shader::<name>` on the material): `sync` brings the
# nodes in step with it, twice a second - a look is built once, its numbers follow the panel.
# Nothing here reaches the game: the converter reads the component, not the nodes.

import os

import bpy

from . import blocks, contract, skein

# The material's mark: what its look was built of (the scene's own `fauri_look` is look.py's).
MARK = "fauri_shader_look"
SLOTS = ("texture0", "texture1", "texture2", "texture3")
STATE = ("blend", "cull", "depth_write", "order") + SLOTS
AXES = {"x": 0, "y": 1, "z": 2, "w": 3, "r": 0, "g": 1, "b": 2, "a": 3}
# The library's file time, and the look names it was found not to hold at that time.
state = {"stamp": None, "absent": set()}


def component(material):
    """The material's shader: its type (`shader::<name>`) and the component's fields by name
    (numbers, tuples of numbers, texts); None for a material without one."""
    if not skein.enabled():
        return None
    for item in getattr(material, "skein_two", []):
        path = item.selected_type_path
        group = getattr(item, skein.hash_over_64(path), None) if path.startswith(contract.SHADER_PREFIX) else None
        if group is None:
            continue
        fields = {}
        for prop in group.bl_rna.properties:
            value = getattr(group, prop.identifier)
            if prop.identifier in ("rna_type", "name", "type_path"):
                continue
            fields[prop.identifier] = tuple(getattr(value, axis) for axis in "xyzw" if hasattr(value, axis)) if hasattr(value, "x") else value
        return path, fields
    return None


def groups(game, names):
    """The look groups of those names: this file's, else linked from the game's library."""
    path = os.path.join(game, *contract.LOOKS_LIBRARY.split("/"))
    stamp = os.path.getmtime(path) if os.path.isfile(path) else None
    if stamp != state["stamp"]:
        # The looks were changed (or made): this file's copies of them are read again.
        for library in bpy.data.libraries:
            if state["stamp"] is not None and os.path.normcase(bpy.path.abspath(library.filepath)) == os.path.normcase(path):
                library.reload()
        state.update(stamp=stamp, absent=set())
    missing = [name for name in names if name not in bpy.data.node_groups and name not in state["absent"]]
    if missing and stamp is not None:
        with bpy.data.libraries.load(path, link=True, relative=True) as (source, target):
            target.node_groups = [name for name in missing if name in source.node_groups]
        state["absent"].update(name for name in missing if name not in bpy.data.node_groups)
    return {name: bpy.data.node_groups[name] for name in names if name in bpy.data.node_groups}


def image(assets, file):
    try:
        return bpy.data.images.load(os.path.join(assets, file), check_existing=True)
    except RuntimeError:
        return None


def plain(tree, fields, images):
    """A shader without a look: its colour times its first texture, unlit; the surface's socket."""
    nodes, links = tree.nodes, tree.links
    color = fields.get("color") or fields.get("tint") or (1.0, 1.0, 1.0, 1.0)
    color = tuple(color) + (1.0,) * (4 - len(color)) if isinstance(color, tuple) else (color, color, color, 1.0)
    emission = nodes.new("ShaderNodeEmission")
    emission.inputs["Color"].default_value = color[:3] + (1.0,)
    alpha = None
    if "texture0" in images:
        tint = nodes.new("ShaderNodeMix")
        tint.data_type, tint.blend_type = "RGBA", "MULTIPLY"
        tint.inputs["Factor"].default_value = 1.0
        # The colour sockets of a Mix node: inputs 6 and 7, output 2.
        links.new(images["texture0"].outputs["Color"], tint.inputs[6])
        tint.inputs[7].default_value = color[:3] + (1.0,)
        links.new(tint.outputs[2], emission.inputs["Color"])
        alpha = images["texture0"].outputs["Alpha"]
    blend = fields.get("blend", "Opaque")
    if blend not in ("Blend", "Add"):
        return emission.outputs[0]
    clear = nodes.new("ShaderNodeBsdfTransparent")
    mix = nodes.new("ShaderNodeAddShader" if blend == "Add" else "ShaderNodeMixShader")
    links.new(clear.outputs[0], mix.inputs[-2])
    links.new(emission.outputs[0], mix.inputs[-1])
    if blend == "Blend":
        mix.inputs[0].default_value = color[3]
        if alpha is not None:
            links.new(alpha, mix.inputs[0])
    return mix.outputs[0]


def build(material, path, fields, found, assets):
    """The material's nodes, made anew: its textures, its look (or the plain one), the output."""
    material.use_nodes = True
    tree = material.node_tree
    nodes, links = tree.nodes, tree.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    images = {}
    for slot in SLOTS:
        picture = image(assets, fields[slot]) if fields.get(slot) else None
        if picture is not None:
            images[slot] = nodes.new("ShaderNodeTexImage")
            images[slot].name, images[slot].image = slot, picture
    looks = []
    if path in found:
        main = nodes.new("ShaderNodeGroup")
        main.name, main.node_tree = MARK, found[path]
        links.new(main.outputs[0], out.inputs["Surface"])
        looks.append((main, None))
        for slot, sampler in images.items():
            if f"{path}.{slot}" in found:
                at = nodes.new("ShaderNodeGroup")
                at.name, at.node_tree = f"{MARK}.{slot}", found[f"{path}.{slot}"]
                links.new(at.outputs[0], sampler.inputs["Vector"])
                looks.append((at, slot))
    else:
        links.new(plain(tree, fields, images), out.inputs["Surface"])
    clock = None
    for node, own in looks:
        for socket in node.inputs:
            base, _, part = socket.name.partition(".")
            if base in images and base != own:
                links.new(images[base].outputs["Alpha" if part == "a" else "Color"], socket)
            elif socket.name == "time":
                # The engine's clock, the same block a material made of nodes uses.
                if clock is None:
                    blocks.ensure()
                    clock = nodes.new("ShaderNodeGroup")
                    clock.name, clock.node_tree = "time", bpy.data.node_groups[contract.BLOCK_TIME]
                links.new(clock.outputs[0], socket)
    for index, node in enumerate(nodes):
        node.location = (-260 * (len(nodes) - index), 0)


def values(material, fields):
    """The look's inputs take the component's numbers, where they differ."""
    for node in material.node_tree.nodes:
        if node.type != "GROUP" or not node.name.startswith(MARK):
            continue
        for socket in node.inputs:
            base, _, part = socket.name.partition(".")
            value = fields.get(base)
            if socket.is_linked or base in STATE or value is None or isinstance(value, str):
                continue
            numbers = value if isinstance(value, tuple) else (value,)
            if part:
                wanted = float(numbers[AXES[part]]) if part in AXES and AXES[part] < len(numbers) else None
            elif socket.type == "RGBA":
                wanted = (tuple(numbers) + (1.0,) * 4)[:4]
            elif socket.type == "VECTOR":
                wanted = (tuple(numbers) + (0.0,) * 3)[:3]
            else:
                wanted = float(numbers[0])
            now = socket.default_value if isinstance(wanted, float) else tuple(socket.default_value)
            if wanted is not None and now != wanted:
                socket.default_value = wanted


def surface(material, fields):
    """Blending and culling as the material's state has them, and its colour in the Solid view."""
    blended = "BLENDED" if fields.get("blend") in ("Blend", "Add") else "DITHERED"
    if material.surface_render_method != blended:
        material.surface_render_method = blended
    culled = fields.get("cull", "Back") == "Back"
    if material.use_backface_culling != culled:
        material.use_backface_culling = culled


def sync(game, assets):
    """Every material with a shader of the game's shows its look, with the component's values."""
    if bpy.app.background:
        return
    shaded = [(material, found) for material in bpy.data.materials if material.library is None and material.override_library is None for found in [component(material)] if found]
    names = {name for _, (path, fields) in shaded for name in [path] + [f"{path}.{slot}" for slot in SLOTS if fields.get(slot)]}
    found = groups(game, sorted(names)) if names else {}
    for material, (path, fields) in shaded:
        made = "|".join([path] + [str(fields.get(slot, "")) for slot in SLOTS] + sorted(name for name in found if name == path or name.startswith(path + ".")) + [str(state["stamp"])])
        if material.get(MARK) != made or material.node_tree is None:
            build(material, path, fields, found, assets)
            material[MARK] = made
        values(material, fields)
        surface(material, fields)
