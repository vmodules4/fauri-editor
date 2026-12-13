# Engine Export: saving a .blend of a game (a folder with import.ron above it) exports it to
# art/export/<name>.glb and runs the engine's converter on that file (asset-import --blender
# ... --only), so the open editor shows the change; with "Push to Quest" on, the game's
# push-quest.ps1 then sends the changed files to the headset (`devassets`). Errors show in a popup and in the sidebar
# panel (3D view, N, tab Engine); the panel also exports by hand. The component types are the
# game's registry.json, loaded into Skein when a file opens and before each export (`registry`).

import os
import subprocess

import bpy

from . import project, registry
from .export import export

state = {"busy": False, "ok": None, "lines": [], "process": None, "place": None, "queue": []}


class EnginePreferences(bpy.types.AddonPreferences):
    bl_idname = __package__

    on_save: bpy.props.BoolProperty(name="Export on save", default=True)  # type: ignore
    converter: bpy.props.StringProperty(  # type: ignore
        name="Converter",
        description="asset-import executable; empty: ENG_ASSET_IMPORT, beside the hub, or the newest build above the game",
        subtype="FILE_PATH",
    )

    push_quest: bpy.props.BoolProperty(  # type: ignore
        name="Push to Quest",
        description="After the converter, run the game's push-quest.ps1: the changed files go to the app on the headset",
        default=False,
    )

    def draw(self, context):
        self.layout.prop(self, "on_save")
        self.layout.prop(self, "converter")
        self.layout.prop(self, "push_quest")


def prefs():
    return bpy.context.preferences.addons[__package__].preferences


def start():
    """Exports the open file and starts the converter; False when the file is no game's."""
    place = project.find(bpy.data.filepath)
    if place is None:
        return False
    state.update(place=place, ok=None, lines=[])
    if not place.listed:
        return fail(f"{place.source} is not in import.ron (section `blender`): the editor will not see it.")
    error = export(place.glb, place.game)
    if error:
        return fail(error)
    exe = project.converter(place.game, bpy.path.abspath(prefs().converter))
    if exe is None:
        return fail("The converter (asset-import) is not found: build it, or set it in the add-on's preferences.")
    steps = [("The converter", "converting", [exe, "--blender", os.path.join(place.game, "import.ron"), place.assets, "--only", place.source])]
    push = os.path.join(place.game, "push-quest.ps1")
    if prefs().push_quest and os.path.isfile(push):
        steps.append(("Push to Quest", "sending to the Quest", ["pwsh", "-NoProfile", "-File", push]))
    state.update(queue=steps, output="")
    launch()
    return True


def launch():
    """Runs the next step: at once without the window, else in the background, polled."""
    what, doing, command = state["queue"][0]
    flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
    cwd = state["place"].game
    if bpy.app.background:
        done = subprocess.run(command, cwd=cwd, capture_output=True, text=True, creationflags=flags)
        finish(done.returncode, done.stdout + done.stderr)
        return
    state["process"] = subprocess.Popen(command, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, creationflags=flags)
    state["busy"] = True
    status(f"Engine: {doing}...")
    bpy.app.timers.register(poll, first_interval=0.2)


def poll():
    process = state["process"]
    if process.poll() is None:
        return 0.2
    finish(process.returncode, process.stdout.read())
    return None


def finish(code, output):
    what, _, _ = state["queue"].pop(0)
    state["output"] = state.get("output", "") + output
    state.update(busy=False, process=None, lines=[line for line in state["output"].splitlines() if line.strip()])
    if code != 0:
        state["queue"] = []
        fail(f"{what} failed:\n" + "\n".join([line for line in output.splitlines() if line.strip()][-8:]))
        return
    if state["queue"]:
        launch()
        return
    if code == 0:
        state["ok"] = True
        target = next((line.split(" -> ")[-1] for line in state["lines"] if line.startswith("converted ")), "")
        print("Engine Export:", output.strip())
        status(f"Engine: {target} updated")
        if not bpy.app.background:
            bpy.app.timers.register(lambda: status(None), first_interval=4.0)
    redraw()


def fail(text):
    state.update(ok=False, busy=False, lines=text.splitlines())
    print("Engine Export FAILED:", text)
    if not bpy.app.background:
        status(None)
        popup(text)
    redraw()
    return True


def popup(text):
    def draw(menu, _context):
        for line in text.splitlines():
            menu.layout.label(text=line)
    wm = bpy.context.window_manager
    if wm.windows:
        with bpy.context.temp_override(window=wm.windows[0]):
            wm.popup_menu(draw, title="Engine Export", icon="ERROR")


def status(text):
    for window in bpy.context.window_manager.windows:
        window.workspace.status_text_set(text)
    return None


def redraw():
    for window in bpy.context.window_manager.windows:
        for area in window.screen.areas:
            if area.type == "VIEW_3D":
                area.tag_redraw()


@bpy.app.handlers.persistent
def on_save(_filepath):
    if not prefs().on_save or state["busy"]:
        return
    if bpy.app.background:
        start()
    else:
        # After the save has finished, not inside it.
        bpy.app.timers.register(lambda: (start(), None)[1], first_interval=0.01)


@bpy.app.handlers.persistent
def on_load(_filepath):
    """A game's file opens with the game's types of now."""
    place = project.find(bpy.data.filepath)
    if place is not None and hasattr(bpy.context.window_manager, "skein"):
        registry.sync(place.game)


class ENGINE_OT_export(bpy.types.Operator):
    """Export this file and convert it for the engine now"""
    bl_idname = "wm.engine_export"
    bl_label = "Export to Engine"

    def execute(self, _context):
        if state["busy"]:
            self.report({"WARNING"}, "Still converting")
        elif not start():
            self.report({"ERROR"}, "This file is in no game folder (no import.ron above it)")
        return {"FINISHED"}


class ENGINE_PT_panel(bpy.types.Panel):
    bl_label = "Engine"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "Engine"

    def draw(self, _context):
        layout = self.layout
        place = project.find(bpy.data.filepath)
        if place is None:
            layout.label(text="Not in a game folder (no import.ron above)", icon="INFO")
            return
        layout.label(text=place.source, icon="EXPORT" if place.listed else "ERROR")
        layout.prop(prefs(), "on_save")
        layout.prop(prefs(), "push_quest")
        layout.operator(ENGINE_OT_export.bl_idname, icon="FILE_REFRESH")
        icon = "TIME" if state["busy"] else {True: "CHECKMARK", False: "ERROR"}.get(state["ok"], "BLANK1")
        box = layout.box()
        box.label(text="Converting..." if state["busy"] else {True: "Done", False: "Failed"}.get(state["ok"], "Not exported yet"), icon=icon)
        for line in state["lines"][-10:]:
            box.label(text=line)


classes = (EnginePreferences, ENGINE_OT_export, ENGINE_PT_panel)


def register():
    for cls in classes:
        bpy.utils.register_class(cls)
    bpy.app.handlers.save_post.append(on_save)
    bpy.app.handlers.load_post.append(on_load)


def unregister():
    if on_save in bpy.app.handlers.save_post:
        bpy.app.handlers.save_post.remove(on_save)
    if on_load in bpy.app.handlers.load_post:
        bpy.app.handlers.load_post.remove(on_load)
    for cls in reversed(classes):
        bpy.utils.unregister_class(cls)
