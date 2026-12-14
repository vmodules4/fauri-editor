# Engine Export: saving a .blend of a game (a folder with project.ron above it) exports it to
# <its folder>/export/<name>.glb and asks the engine to import it (`save`), so the open editor
# shows the change. Errors show in a popup and in the sidebar panel (3D view, N, tab Engine);
# the panel also exports by hand. The component types are the game's registry.json, loaded into
# Skein when a file opens and before each export (`registry`). While the hub is open, Blender
# is linked with the engine's editor: the selection and the camera are shared (`link`,
# `camera`), the objects are told apart by lasting ids (`ids`), and the editor's window sits in
# one of this window's areas (`dock`; Alt+F7 switches the layouts, `layout`). A game's file shows in the 3D view as the game draws it:
# materials, the scene's lamps and ambient light (`look`).

import os

import bpy

from . import dock, follow, heights, ids, layout as layouts, link, look, looks, popups, registry, save
from .save import state


class EnginePreferences(bpy.types.AddonPreferences):
    bl_idname = __package__

    on_save: bpy.props.BoolProperty(name="Export on save", default=True)  # type: ignore
    eng: bpy.props.StringProperty(  # type: ignore
        name="Engine command",
        description="The eng executable; empty: ENG_CLI, else the newest of the hub's folder and the builds above the game",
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
        self.layout.prop(self, "eng")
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
    # A Blender the session itself runs (ENG_SESSION_JOB) is one of its jobs: it asks for nothing.
    if not save.prefs().on_save or state["busy"] or os.environ.get("ENG_SESSION_JOB"):
        return
    if bpy.app.background:
        save.start()
    else:
        # After the save has finished, not inside it.
        bpy.app.timers.register(lambda: (save.start(), None)[1], first_interval=0.01)


@bpy.app.handlers.persistent
def before_save(_filepath):
    """The objects' ids are in the saved file, and its world is the scene's ambient light."""
    here = save.place()
    if here is not None and not isinstance(here, str):
        ids.assign()
        look.apply()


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


class ENGINE_OT_export(bpy.types.Operator):
    """Export this file and import it into the engine now"""
    bl_idname = "wm.engine_export"
    bl_label = "Export to Engine"

    def execute(self, _context):
        if state["busy"]:
            self.report({"WARNING"}, "Still importing")
        elif not save.start():
            self.report({"ERROR"}, "This file is in no game folder (no project.ron above it)")
        return {"FINISHED"}


class ENGINE_OT_look(bpy.types.Operator):
    """Show this file as the game draws it: materials, the scene's lamps and ambient light, colours without a film curve, the heights under fogs measured again"""
    bl_idname = "wm.engine_look"
    bl_label = "Game Look"

    def execute(self, _context):
        look.apply(force=True)
        heights.bake()
        return {"FINISHED"}


class ENGINE_OT_layout(bpy.types.Operator):
    """The engine's view in this window: Blender alone, the view beside the 3D view, the view alone (Alt+F7 goes round)"""
    bl_idname = "wm.engine_layout"
    bl_label = "Engine View Layout"

    to: bpy.props.EnumProperty(items=[("NEXT", "Next", ""), ("BLENDER", "Blender", ""), ("SPLIT", "Split", ""), ("VIEW", "View", "")], default="NEXT")  # type: ignore

    def execute(self, context):
        if not save.prefs().dock:
            save.prefs().dock = True  # the view comes in, beside the 3D view
            if self.to in ("NEXT", "SPLIT"):
                return {"FINISHED"}
        layouts.go(context.window, self.to.lower())
        return {"FINISHED"}


class ENGINE_PT_panel(bpy.types.Panel):
    bl_label = "Engine"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "Engine"

    def draw(self, context):
        layout = self.layout
        here = save.place()
        if here is None:
            layout.label(text="Not in a game folder (no project.ron above)", icon="INFO")
            return
        if isinstance(here, str):
            layout.label(text=here.splitlines()[0], icon="ERROR")
            return
        layout.label(text=here.source, icon="EXPORT" if here.listed else "ERROR")
        layout.prop(save.prefs(), "on_save")
        layout.prop(save.prefs(), "link")
        layout.label(text="Linked with the editor" if link.state["sock"] is not None else "No hub open: not linked", icon="LINKED" if link.state["sock"] is not None else "UNLINKED")
        layout.operator(ENGINE_OT_export.bl_idname, icon="FILE_REFRESH")
        layout.operator(ENGINE_OT_look.bl_idname, icon="SHADING_RENDERED")
        if dock.WINDOWS:
            layout.prop(save.prefs(), "dock")
            row = layout.row(align=True)
            shown = layouts.now(context.window) if save.prefs().dock else None
            for to, text in (("BLENDER", "Blender"), ("SPLIT", "Split"), ("VIEW", "View")):
                row.operator(ENGINE_OT_layout.bl_idname, text=text, depress=shown == to.lower()).to = to
            layout.label(text="Alt+F7 goes round the three", icon="INFO")
            why = popups.problem()
            if why:
                layout.label(text=why, icon="ERROR")
        icon = "TIME" if state["busy"] else {True: "CHECKMARK", False: "ERROR"}.get(state["ok"], "BLANK1")
        box = layout.box()
        box.label(text="Importing..." if state["busy"] else {True: "Done", False: "Failed"}.get(state["ok"], "Not exported yet"), icon=icon)
        for line in state["lines"][-10:]:
            box.label(text=line)


classes = (EnginePreferences, ENGINE_OT_export, ENGINE_OT_look, ENGINE_OT_layout, ENGINE_PT_panel)
keys = []


def register():
    for cls in classes:
        bpy.utils.register_class(cls)
    bpy.app.handlers.save_pre.append(before_save)
    bpy.app.handlers.save_post.append(on_save)
    bpy.app.handlers.load_post.append(on_load)
    dock.register()
    follow.register()
    # Alt+F7 in any of Blender's editors (not there without a window: a job's Blender).
    config = bpy.context.window_manager.keyconfigs.addon
    if config is not None:
        keymap = config.keymaps.new(name="Window", space_type="EMPTY")
        keys.append((keymap, keymap.keymap_items.new(ENGINE_OT_layout.bl_idname, "F7", "PRESS", alt=True)))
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
