# The Engine Scene Height block in Blender's view. The game reads the scene's depth: the height
# of what lies behind the surface along the view's ray (a ground fog is dense where the floor lies
# far below it and thin where something stands in it). Blender's material nodes have no scene
# depth, so the block would give its Floor everywhere - a fog as dense as water.
#
# Instead, for each material using the block, the scene under its surface is baked as a volume:
# `LAYERS` slices between the surface and what lies under it, `SIZE` x `SIZE` cells over the
# extent of its objects, a cell marked where any surface passes through it (floors, walls,
# curtains, a bottle - the parts under a board too: a ray passes under it, as in the game). The
# material gets a copy of the block of its own (`Engine Scene Height.<material>`) that follows
# the view's ray below the surface through that volume to where it meets the scene (march.py).
#
# Only Blender's view sees this: the export names the copy as the block (blocks.base), and the
# game computes the height itself. The volume is made when a file opens (a few seconds for a
# large scene) and by the panel's Game Look after the scene moved; it is not kept in the file.

import bpy
import numpy
from mathutils import Vector

from . import blocks, march, overrides
from .contract import BLOCK_SCENE_HEIGHT

SIZE = 256
LAYERS = 32
# The volume reaches this far under the surface at most (the fog is thick long before).
DEEPEST = 0.8
# Points of a surface, a square cell of its area; of all of an object's surfaces at most.
DENSE = 24.0
LIMIT = 6_000_000


def users():
    """The materials this file uses that use the block, with those nodes: its own, and the ones
    it links (a stand-in is made for those when they are baked, overrides.py)."""
    for material in bpy.data.materials:
        if material.node_tree is not None:
            found = [node for node in material.node_tree.nodes if node.type == "GROUP" and node.node_tree and blocks.base(node.node_tree.name) == BLOCK_SCENE_HEIGHT]
            if found:
                yield material, found


def measure(material, depsgraph):
    """The volume under the objects using `material`: its extent (x0, y0, width, depth, bottom,
    top) and its cells, layer by layer from the bottom (True: a surface is there)."""
    objects = [obj for obj in bpy.context.scene.objects if obj.type == "MESH" and any(slot.material == material for slot in obj.material_slots)]
    if not objects:
        return None
    corners = [obj.matrix_world @ Vector(corner) for obj in objects for corner in obj.bound_box]
    x0, y0 = min(c.x for c in corners), min(c.y for c in corners)
    width, depth = max(max(c.x for c in corners) - x0, 1e-3), max(max(c.y for c in corners) - y0, 1e-3)
    top = max(c.z for c in corners)
    found = [points for points in surfaces(depsgraph, {obj.name for obj in objects}, (x0, y0, x0 + width, y0 + depth), top, max(width, depth) / SIZE)]
    points = numpy.concatenate(found) if found else numpy.zeros((0, 3))
    points = points[points[:, 2] >= top - DEEPEST]
    bottom = max(float(points[:, 2].min()) if len(points) else top - DEEPEST, top - DEEPEST)
    bottom = min(bottom, top - 0.05)
    cells = numpy.zeros((LAYERS, SIZE, SIZE), dtype=bool)
    column = numpy.clip(((points[:, 0] - x0) / width * SIZE).astype(int), 0, SIZE - 1)
    row = numpy.clip(((points[:, 1] - y0) / depth * SIZE).astype(int), 0, SIZE - 1)
    layer = numpy.clip(((points[:, 2] - bottom) / (top - bottom) * LAYERS).astype(int), 0, LAYERS - 1)
    cells[layer, row, column] = True
    # Not grown: a ray passing just by a thing must not meet it (the steps along the ray are
    # shorter than a cell, so a wall a cell thin is not stepped over).
    return (x0, y0, width, depth, bottom, top), cells


def surfaces(depsgraph, skipped, area, top, cell):
    """Points all over the scene's surfaces (instances of collections too) under `top` and over
    `area` (x0, y0, x1, y1), a few a cell: walls and curtains count as much as floors."""
    random = numpy.random.default_rng(1)
    # What an instance gives lasts only while they are gone through: their places first.
    placed = [(instance.object.original.name, numpy.array(instance.matrix_world)) for instance in depsgraph.object_instances if instance.object.type == "MESH" and instance.object.original.name not in skipped]
    meshes = {}
    for key, matrix in placed:
        if key not in meshes:
            obj = bpy.data.objects[key].evaluated_get(depsgraph)
            mesh = obj.to_mesh()
            mesh.calc_loop_triangles()
            corners = numpy.empty(len(mesh.vertices) * 3)
            mesh.vertices.foreach_get("co", corners)
            triangles = numpy.empty(len(mesh.loop_triangles) * 3, dtype=numpy.int64)
            mesh.loop_triangles.foreach_get("vertices", triangles)
            meshes[key] = (corners.reshape(-1, 3), triangles.reshape(-1, 3))
            obj.to_mesh_clear()
        corners, triangles = meshes[key]
        if not len(triangles):
            continue
        world = corners @ matrix[:3, :3].T + matrix[:3, 3]
        a, b, c = world[triangles[:, 0]], world[triangles[:, 1]], world[triangles[:, 2]]
        low, high = numpy.minimum(numpy.minimum(a, b), c), numpy.maximum(numpy.maximum(a, b), c)
        near = (low[:, 2] <= top) & (high[:, 2] >= top - DEEPEST) & (high[:, 0] >= area[0]) & (low[:, 0] <= area[2]) & (high[:, 1] >= area[1]) & (low[:, 1] <= area[3])
        if not near.any():
            continue
        a, b, c = a[near], b[near], c[near]
        size = 0.5 * numpy.linalg.norm(numpy.cross(b - a, c - a), axis=1)
        # Enough points that no cell of a wall is left out (a ray would pass through the gap),
        # however large the triangle (a floor is a few large ones).
        count = numpy.maximum(numpy.ceil(size / (cell * cell) * DENSE), 3)
        if count.sum() > LIMIT:
            count = numpy.maximum(count * (LIMIT / count.sum()), 1)
        count = count.astype(int)
        which = numpy.repeat(numpy.arange(len(a)), count)
        u, v = random.random(len(which)), random.random(len(which))
        flip = u + v > 1.0
        u[flip], v[flip] = 1.0 - u[flip], 1.0 - v[flip]
        points = a[which] + (b - a)[which] * u[:, None] + (c - a)[which] * v[:, None]
        yield points[points[:, 2] <= top]


def picture(name, cells):
    """The volume as one image: its layers side by side, `march.TILES` a row (red 1: a surface)."""
    side = SIZE * march.TILES
    image = bpy.data.images.get(name)
    if image is None or tuple(image.size) != (side, side):
        if image is not None:
            bpy.data.images.remove(image)
        image = bpy.data.images.new(name, side, side, alpha=False)
    atlas = numpy.zeros((side, side), dtype=numpy.float32)
    for layer in range(LAYERS):
        row, column = divmod(layer, march.TILES)
        atlas[row * SIZE:(row + 1) * SIZE, column * SIZE:(column + 1) * SIZE] = cells[layer]
    pixels = numpy.zeros((side, side, 4), dtype=numpy.float32)
    pixels[..., 0], pixels[..., 3] = atlas, 1.0
    image.pixels.foreach_set(pixels.ravel())
    image.update()
    return image


def bake(force=False):
    """Every material using the block gets the scene under it (not without a window - an export
    job - unless `force`: a script that renders)."""
    if bpy.app.background and not force:
        return
    depsgraph = bpy.context.evaluated_depsgraph_get()
    for material, found in list(users()):
        measured = measure(material, depsgraph)
        if measured is None:
            continue
        extent, cells = measured
        name = f"{BLOCK_SCENE_HEIGHT}.{material.name}"
        tree = march.group(name, picture(name, cells), extent, LAYERS)
        material = overrides.editable(material)
        for node in found:
            overrides.give(material, material.node_tree.nodes[node.name], tree)
