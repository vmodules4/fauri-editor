# The game's shaders in Blender follow what changes, when it changes: a material or a node tree
# (a value in the panel, a node) - Blender says so (`depsgraph_update_post`), and the looks
# (looks.py) and the engine's blocks (blocks.py) are brought in step once Blender is done with
# that change. Nothing is looked at while nothing changes; a slow timer only catches what
# Blender says nothing of: the game's looks.blend or its shared materials changed on disk.

import bpy

from . import blocks, link, looks, nodes, overrides, shared

SLOW = 5.0
pending = {"looks": False}


def now():
    """The materials with the game's shaders get their looks and the panel's values."""
    pending["looks"] = False
    try:
        here = link.where()
        if here is not None and not isinstance(here, str):
            blocks.ensure(here.game)
            looks.sync(here.game, here.assets)
            for material in bpy.data.materials:
                if material.library is None:
                    nodes.viewport(material)
    except Exception as error:  # a timer that raises is dropped
        print("Engine looks:", repr(error))
    return None


@bpy.app.handlers.persistent
def changed(_scene, depsgraph):
    if pending["looks"]:
        return
    if any(isinstance(update.id, (bpy.types.Material, bpy.types.NodeTree)) for update in depsgraph.updates):
        pending["looks"] = True
        bpy.app.timers.register(now, first_interval=0.1)


def slow():
    try:
        here = link.where()
        # The shared materials were saved in another Blender: read again, the fog's stand-ins back.
        if here is not None and not isinstance(here, str) and shared.reload(here.game):
            overrides.restore()
    except Exception as error:  # a timer that raises is dropped
        print("Engine library:", repr(error))
    now()
    return SLOW


def register():
    bpy.app.handlers.depsgraph_update_post.append(changed)
    if not bpy.app.background:
        bpy.app.timers.register(slow, first_interval=1.0, persistent=True)


def unregister():
    if changed in bpy.app.handlers.depsgraph_update_post:
        bpy.app.handlers.depsgraph_update_post.remove(changed)
    for timer in (slow, now):
        if bpy.app.timers.is_registered(timer):
            bpy.app.timers.unregister(timer)
