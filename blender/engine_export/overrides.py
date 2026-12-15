# Blender's view changes a few materials only for itself: the fog's block becomes a copy that
# reads the scene (heights.py). A material linked from another file (the shared library,
# shared.py) cannot be changed here, so it gets an override - a local stand-in Blender keeps in
# step with the library - and the stand-in is changed instead.
#
# The stand-ins are Blender's view only: before a save they give way to the linked materials (the
# file keeps only the link), after it they come back with the same node groups. Nothing is baked
# again for a save.

import bpy

# The linked material's name and file -> {its node's name: the group the view gives it}.
groups = {}


def key(material):
    return material.name, material.library.filepath if material.library else ""


def editable(material):
    """The material to change for Blender's view: this file's own, else a stand-in of the linked
    one (made now when there is none)."""
    if material.library is None:
        return material
    for other in bpy.data.materials:
        if other.override_library is not None and other.override_library.reference == material:
            return other
    return material.override_create(remap_local_usages=True)


def give(material, node, tree):
    """The view's group for a node of `material` (this file's own, or a stand-in)."""
    if material.override_library is not None and material.override_library.reference is not None:
        groups.setdefault(key(material.override_library.reference), {})[node.name] = tree.name
    if node.node_tree != tree:
        node.node_tree = tree


def lift():
    """The stand-ins give way to the linked materials (before a save)."""
    for material in list(bpy.data.materials):
        reference = material.override_library.reference if material.override_library is not None else None
        if reference is not None and key(reference) in groups:
            material.user_remap(reference)
            bpy.data.materials.remove(material)


def restore():
    """The stand-ins come back, with the groups they had (after a save, after the library was
    read again)."""
    for material in list(bpy.data.materials):
        given = groups.get(key(material)) if material.library is not None else None
        if not given or material.users == 0:
            continue
        stand_in = editable(material)
        for name, tree in given.items():
            node = stand_in.node_tree.nodes.get(name) if stand_in.node_tree else None
            if node is not None and tree in bpy.data.node_groups and node.node_tree != bpy.data.node_groups[tree]:
                node.node_tree = bpy.data.node_groups[tree]
