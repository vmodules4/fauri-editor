# Run by shared.py in a Blender of its own, not imported by the add-on: copies materials into
# the game's library of shared materials (made when there is none), as assets, and saves it.
#
#   blender --background --python library_job.py -- <library> <from.blend> <name>...
#
# A material comes as the game draws it, not as one file's view showed it: an engine block's
# copy for that view (the fog's baked scene, heights.py) is the block again. The library keeps
# the nodes of its materials made of nodes (`fauri_nodes`, nodes.py): a file that links one
# exports them from there. The paths of images and node libraries are made relative to the
# library. Prints SHARED <name> for each.

import os
import sys

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.dirname(__file__)))
from engine_export import blocks, nodes, project  # noqa: E402

library, source, *names = sys.argv[sys.argv.index("--") + 1:]
bpy.context.preferences.filepaths.save_version = 0  # no library.blend1 beside it
if os.path.isfile(library):
    bpy.ops.wm.open_mainfile(filepath=library)
else:
    bpy.ops.wm.read_homefile(use_empty=True)
game = project.game_of(library)
known = set(bpy.data.materials.keys())
with bpy.data.libraries.load(source) as (found, target):
    target.materials = [name for name in names if name in found.materials and name not in known]
blocks.ensure(game)
for material in target.materials:
    if material is None:
        continue
    material.use_fake_user = True
    material.asset_mark()
    for node in material.node_tree.nodes if material.node_tree else []:
        tree = node.node_tree if node.type == "GROUP" else None
        if tree is not None and blocks.base(tree.name) != tree.name:
            node.node_tree = bpy.data.node_groups[blocks.base(tree.name)]
# What the view's copies held (their baked scenes) goes with them.
bpy.data.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
os.makedirs(os.path.dirname(library), exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=library, compress=True)
bpy.ops.file.make_paths_relative()
nodes.write(game)
bpy.ops.wm.save_mainfile(compress=True)
for material in target.materials:
    if material is not None:
        print("SHARED", material.name)
