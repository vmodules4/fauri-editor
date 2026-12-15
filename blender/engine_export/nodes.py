# A material made of Blender's shader nodes becomes a shader of the game: before the export
# its nodes are written into the material (`fauri_nodes`, a custom property that the export
# carries as glTF extras), and the engine's converter generates the shader from them
# (asset-import, `blender/nodes`). Which nodes it knows, and how their numbers become constants
# and parameters, is said there and in the README.
#
# Such a material is one whose surface is not a Principled BSDF (that one is exported as a
# standard material) and that has no shader of the game's own (a Skein `shader::` component)
# and names no material file (`bsn_material`).
#
# What is written: the nodes that reach the surface, by name - the kind, the label, the
# settings, and each input by its identifier (by its name for a node group, whose identifiers
# say nothing): its value, and the node and output it is linked from (reroutes are followed).
# An image is named by its path from the game's folder, so the same file gives the same export
# on every machine. A group's name loses Blender's `.001`.

import json
import os
import re

import bpy

from . import blocks, contract

KEY = contract.NODES_KEY
SETTINGS = ("operation", "use_clamp", "blend_type", "data_type", "factor_mode", "clamp_factor", "clamp_result", "vector_type", "interpolation_type", "clamp", "mode")


def source(socket):
    """The node and output `socket` is fed from, through reroutes; None when nothing is."""
    while socket.is_linked:
        link = socket.links[0]
        if link.from_node.type != "REROUTE":
            return link.from_node, link.from_socket
        socket = link.from_node.inputs[0]
    return None


def key(node, socket):
    return socket.name if node.type == "GROUP" else socket.identifier


def surface(material):
    """The node and output plugged into the material's surface, or None."""
    tree = material.node_tree
    out = tree.get_output_node("EEVEE") if tree is not None else None
    return source(out.inputs["Surface"]) if out is not None else None


def reached(node):
    """`node` and every node it is fed from."""
    found, queue = {node.name: node}, [node]
    while queue:
        for socket in queue.pop().inputs:
            fed = source(socket)
            if fed is not None and fed[0].name not in found:
                found[fed[0].name] = fed[0]
                queue.append(fed[0])
    return found


def foreign(material):
    """Another file's material: linked (from the shared library), or a stand-in for Blender's view
    of a linked one (overrides.py). Its nodes are written when its own file is saved."""
    return material.library is not None or material.override_library is not None


def shader_component(material):
    """The material has a shader of the game's own (a Skein `shader::` component) - read from
    the file's data when Skein is not enabled (a Blender started without add-ons)."""
    items = getattr(material, "skein_two", None)
    if items is None:
        items = material.get("skein_two") or []
    for item in items:
        path = item.selected_type_path if hasattr(item, "selected_type_path") else item.get("selected_type_path", "")
        if str(path).startswith(contract.SHADER_PREFIX):
            return True
    return False


def made_of_nodes(material):
    """The nodes of a material that is to become a shader of the game, by name; else None."""
    if foreign(material) or "bsn_material" in material:
        return None
    if shader_component(material):
        return None
    top = surface(material)
    nodes = reached(top[0]) if top is not None else {}
    return nodes if nodes and all(node.type != "BSDF_PRINCIPLED" for node in nodes.values()) else None


def image(node, game):
    """The node's image file as a path from the game's folder; empty for none, or one kept
    inside the .blend."""
    picture = node.image
    if picture is None or picture.packed_file is not None or not picture.filepath:
        return ""
    file = bpy.path.abspath(picture.filepath, library=picture.library)
    try:
        return os.path.relpath(file, game).replace("\\", "/")
    except ValueError:  # on another drive than the game
        return file.replace("\\", "/")


def plain(value):
    return value if isinstance(value, (int, float, bool, str)) else [float(part) for part in value]


def described(node, game):
    entry = {"type": node.type, "label": node.label, "muted": bool(node.mute), "set": {}, "in": {}}
    if node.mute:
        # What Blender passes through a muted node: each output's input.
        entry["through"] = {key(node, link.to_socket): key(node, link.from_socket) for link in node.internal_links}
    for name in SETTINGS:
        if hasattr(node, name):
            entry["set"][name] = plain(getattr(node, name))
    if node.type == "TEX_IMAGE":
        entry["set"]["image"] = image(node, game)
    elif node.type == "VALTORGB":
        entry["set"]["interpolation"] = node.color_ramp.interpolation
        entry["set"]["stops"] = [[float(stop.position), plain(stop.color)] for stop in node.color_ramp.elements]
    elif node.type in ("VALUE", "RGB"):
        entry["set"]["value"] = plain(node.outputs[0].default_value)
    elif node.type == "GROUP":
        entry["set"]["group"] = blocks.base(re.sub(r"\.\d{3}$", "", node.node_tree.name)) if node.node_tree else ""
    for socket in node.inputs:
        slot = {}
        if hasattr(socket, "default_value"):
            slot["value"] = plain(socket.default_value)
        fed = source(socket)
        if fed is not None:
            slot["from"] = [fed[0].name, key(fed[0], fed[1])]
        entry["in"][key(node, socket)] = slot
    return entry


def viewport(material):
    """A material of nodes that lets what lies behind it through is drawn blended in Blender's
    view, as the game draws it (Blender's own default dithers it: a dense, grainy sheet)."""
    nodes = made_of_nodes(material)
    if nodes and any(node.type == "BSDF_TRANSPARENT" for node in nodes.values()) and material.surface_render_method != "BLENDED":
        material.surface_render_method = "BLENDED"


def write(game):
    """Every material of the file made of nodes gets them written out; the others lose what
    an earlier export wrote."""
    for material in bpy.data.materials:
        if foreign(material):
            continue
        nodes = made_of_nodes(material)
        if nodes is None:
            if KEY in material:
                del material[KEY]
            continue
        top = surface(material)
        graph = {"cull": bool(material.use_backface_culling), "surface": [top[0].name, key(top[0], top[1])], "nodes": {name: described(node, game) for name, node in nodes.items()}}
        text = json.dumps(graph, sort_keys=True, separators=(",", ":"))
        if material.get(KEY) != text:
            material[KEY] = text
