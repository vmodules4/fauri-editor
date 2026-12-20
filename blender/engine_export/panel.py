# The sidebar's Engine panel (3D view, N, tab Engine) and what its buttons do: export now, the
# game's look, the engine view's layout, the selected object's material - this file's own
# or the game's shared one (shared.py) - and a label's text key (texts.py).

import os
import subprocess

import bpy

from . import dock, heights, layout as layouts, link, look, popups, save, shared, texts
from .save import state


def own(here):
    return here is not None and not isinstance(here, str)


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


class ENGINE_OT_share(bpy.types.Operator):
    """Keep this material once, in the game's shared materials (art/materials.blend), linked into this file: every file that shares it shows the same. When the library has one of this name already, this file's own copy gives way to it"""
    bl_idname = "wm.engine_share_material"
    bl_label = "Share Material"

    def execute(self, context):
        here = save.place()
        material = context.object.active_material if context.object else None
        if not own(here) or material is None:
            return {"CANCELLED"}
        error = shared.share([material], here.game)
        if error:
            self.report({"ERROR"}, error)
            return {"CANCELLED"}
        heights.bake()
        self.report({"INFO"}, f"{material.name} is shared: change it in {os.path.basename(shared.path(here.game))}")
        return {"FINISHED"}


class ENGINE_OT_open_library(bpy.types.Operator):
    """Open the game's shared materials in a Blender of their own: a material changed and saved there changes in every file that links it"""
    bl_idname = "wm.engine_open_library"
    bl_label = "Open Shared Materials"

    def execute(self, _context):
        here = save.place()
        if own(here) and os.path.isfile(shared.path(here.game)):
            subprocess.Popen([bpy.app.binary_path, shared.path(here.game)])
        return {"FINISHED"}


def material(layout, context, here):
    """The selected object's material: shared, or this file's own (with Share)."""
    chosen = context.object.active_material if context.object else None
    if chosen is None:
        return
    box = layout.box()
    if shared.of_library(chosen, here.game):
        box.label(text=f"{chosen.name}: shared", icon="LINKED")
        box.operator(ENGINE_OT_open_library.bl_idname, icon="FILE_FOLDER")
    elif chosen.name in shared.names(here.game):
        box.label(text=f"{chosen.name}: the library has its own", icon="ERROR")
        box.operator(ENGINE_OT_share.bl_idname, text="Use the Shared One", icon="LINKED")
    else:
        box.label(text=f"{chosen.name}: this file's own", icon="MATERIAL")
        box.operator(ENGINE_OT_share.bl_idname, icon="LINKED")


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
        if shared.is_library(here.game):
            layout.label(text="The game's shared materials", icon="LINKED")
            layout.label(text="Saved: the files that link them are imported again")
            return
        layout.label(text=here.source, icon="EXPORT" if here.listed else "ERROR")
        layout.prop(save.prefs(), "on_save")
        layout.prop(save.prefs(), "link")
        layout.label(text="Linked with the editor" if link.state["sock"] is not None else "No hub open: not linked", icon="LINKED" if link.state["sock"] is not None else "UNLINKED")
        layout.operator(ENGINE_OT_export.bl_idname, icon="FILE_REFRESH")
        layout.operator(ENGINE_OT_look.bl_idname, icon="SHADING_RENDERED")
        material(layout, context, here)
        texts.draw(layout, context)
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


classes = (ENGINE_OT_export, ENGINE_OT_look, ENGINE_OT_layout, ENGINE_OT_share, ENGINE_OT_open_library, ENGINE_PT_panel) + texts.classes
