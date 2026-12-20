# Fauri Export: saving a .blend of a game (a folder with project.ron above it) exports it to
# <its folder>/export/<name>.glb and asks the engine to import it (`save`), so the open editor
# shows the change. Errors show in a popup and in the sidebar panel (3D view, N, tab Engine);
# the panel also exports by hand. The component types are the game's registry.json, loaded into
# Skein when a file opens and before each export (`registry`). While the hub is open, Blender
# is linked with the engine's editor: the selection and the camera are shared (`link`,
# `camera`), the objects are told apart by lasting ids (`ids`), and the editor's window sits in
# one of this window's areas (`dock`; Alt+F7 switches the layouts, `layout`). A game's file shows in the 3D view as the game draws it:
# materials, the scene's lamps and ambient light (`look`). A material several files use is kept
# once, in the game's shared materials, and linked (`shared`). A label's text key is a field of
# the panel, searched in the game's tables (`texts`, `ftl`). The panel is `panel`.

import os

import bpy

from . import dock, follow, heights, ids, layout as layouts, link, look, looks, nodes, overrides, panel, registry, save, shared, texts
from .save import state


class EnginePreferences(bpy.types.AddonPreferences):
    bl_idname = __package__

    on_save: bpy.props.BoolProperty(name="Export on save", default=True)  # type: ignore
    fauri: bpy.props.StringProperty(  # type: ignore
        name="Engine command",
        description="The fauri executable; empty: FAURI_CLI, else the newest of the hub's folder and the builds above the game",
        subtype="FILE_PATH",
    )
    link: bpy.props.BoolProperty(  # type: ignore
        name="Link with the editor",
        description="Share the selection and the camera with the engine's editor (through the hub)",
        default=True,
    )
    dock: bpy.props.BoolProperty(  # type: ignore
        name="Engine view inside Blender",
        description="The engine's editor shows in an area of this window instead of a window of its own (Windows)",
        default=True,
        update=lambda self, _context: docking(self.dock),
    )
    start: bpy.props.EnumProperty(  # type: ignore
        name="Layout on open",
        description="The layout a file gets the first time it is opened (Alt+F7 switches; the choice is then kept with the file)",
        items=[("BLENDER", "Blender alone", "No engine view until Alt+F7"), ("SPLIT", "Blender and the view", "The engine's view beside the 3D view"), ("VIEW", "The view alone", "The engine's view over the whole window")],
        default="SPLIT",
    )

    def draw(self, context):
        self.layout.prop(self, "on_save")
        self.layout.prop(self, "fauri")
        self.layout.prop(self, "link")
        self.layout.prop(self, "dock")
        self.layout.prop(self, "start")


def docking(on):
    """The switch: off closes the view's area (the editor gets a window of its own), on puts
    the view beside the 3D view again."""
    for window in list(bpy.context.window_manager.windows)[:1]:
        layouts.go(window, "split" if on else "blender")


@bpy.app.handlers.persistent
def on_save(_filepath):
    # The fog's stand-ins for linked materials, back in Blender's view (before_save took them).
    overrides.restore()
    # A Blender the session itself runs (FAURI_SESSION_JOB) is one of its jobs: it asks for nothing.
    if not save.prefs().on_save or state["busy"] or os.environ.get("FAURI_SESSION_JOB"):
        return
    here = save.place()
    if here is not None and not isinstance(here, str) and shared.is_library(here.game):
        # Nothing is made of the library itself: the session imports the files that link it.
        save.status("Engine: shared materials saved")
        return
    if bpy.app.background:
        save.start()
    else:
        # After the save has finished, not inside it.
        bpy.app.timers.register(lambda: (save.start(), None)[1], first_interval=0.01)


@bpy.app.handlers.persistent
def before_save(_filepath):
    """The objects' ids are in the saved file, and its world is the scene's ambient light; the
    file keeps the links to shared materials, not the view's stand-ins of them. The library
    of shared materials keeps their nodes, for the files that link them to export."""
    overrides.lift()
    here = save.place()
    if here is not None and not isinstance(here, str):
        ids.assign()
        look.apply()
        if shared.is_library(here.game):
            nodes.write(here.game)


def bake_later():
    try:
        heights.bake()
    except Exception as error:  # a timer that raises is dropped
        print("Engine heights:", repr(error))
    return None


@bpy.app.handlers.persistent
def on_load(_filepath):
    """A game's file opens with the game's types of now, looking as the game shows it."""
    here = save.place()
    if here is not None and not isinstance(here, str) and hasattr(bpy.context.window_manager, "skein"):
        registry.sync(here.game)
        ids.assign()
        look.apply()
        looks.sync(here.game, here.assets)
        # The scene's heights under the fogs, once the file's objects are all there.
        if not bpy.app.background:
            bpy.app.timers.register(bake_later, first_interval=0.5)


classes = (EnginePreferences,) + panel.classes
keys = []


def register():
    for cls in classes:
        bpy.utils.register_class(cls)
    bpy.app.handlers.save_pre.append(before_save)
    bpy.app.handlers.save_post.append(on_save)
    bpy.app.handlers.load_post.append(on_load)
    dock.register()
    follow.register()
    texts.register()
    # Alt+F7 in any of Blender's editors (not there without a window: a job's Blender).
    config = bpy.context.window_manager.keyconfigs.addon
    if config is not None:
        keymap = config.keymaps.new(name="Window", space_type="EMPTY")
        keys.append((keymap, keymap.keymap_items.new(panel.ENGINE_OT_layout.bl_idname, "F7", "PRESS", alt=True)))
    if not bpy.app.background:
        bpy.app.timers.register(link.tick, first_interval=0.0, persistent=True)


def unregister():
    if on_save in bpy.app.handlers.save_post:
        bpy.app.handlers.save_post.remove(on_save)
    if before_save in bpy.app.handlers.save_pre:
        bpy.app.handlers.save_pre.remove(before_save)
    if bpy.app.timers.is_registered(link.tick):
        bpy.app.timers.unregister(link.tick)
    follow.unregister()
    texts.unregister()
    if bpy.app.timers.is_registered(bake_later):
        bpy.app.timers.unregister(bake_later)
    link.disconnect()
    dock.unregister()
    for keymap, item in keys:
        keymap.keymap_items.remove(item)
    keys.clear()
    if on_load in bpy.app.handlers.load_post:
        bpy.app.handlers.load_post.remove(on_load)
    for cls in reversed(classes):
        bpy.utils.unregister_class(cls)
