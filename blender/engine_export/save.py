# What a save does: the open .blend is exported here, in this Blender (it has the file open,
# no second Blender starts), and the engine's command is asked to import it (`eng import
# --exported`). With the hub open the command hands the job to the hub's session, which shows
# it and its problems; without one it converts the file itself. What happens after the import
# (the editor's reload, the push to a headset) is the session's business, not this add-on's.
#
# From the save until the import is asked for, a claim file lies beside the export: the session
# watches the .blend files and would otherwise start its own export of the one just saved.

import os
import subprocess

import bpy

from . import instances, project
from .export import export

state = {"busy": False, "ok": None, "lines": [], "process": None}
FLAGS = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0


def prefs():
    return bpy.context.preferences.addons[__package__].preferences


def place(fresh=False):
    return project.find(bpy.data.filepath, bpy.path.abspath(prefs().eng), fresh)


def start():
    """Exports the open file and asks for its import; False when the file is no game's."""
    here = place(fresh=True)
    if here is None:
        return False
    state.update(ok=None, lines=[])
    if isinstance(here, str):
        return fail(here)
    if not here.listed:
        return fail(f"Nothing is made of this file: put it below art/scenes or art/prefabs, or name it in import.ron (section `blender`).")
    os.makedirs(os.path.dirname(here.claim), exist_ok=True)
    open(here.claim, "w").close()
    error = export(here)
    if error:
        os.remove(here.claim)
        subprocess.Popen([here.eng, "report", here.blend, error], creationflags=FLAGS)
        return fail(error)
    command = [here.eng, "import", here.blend, "--exported"]
    for link in instances.links():
        command += ["--link", os.path.abspath(link)]
    if prefs().push_quest:
        command.append("--push")
    if bpy.app.background:
        done = subprocess.run(command, capture_output=True, text=True, creationflags=FLAGS)
        finish(done.returncode, done.stdout + done.stderr)
        return True
    state["process"] = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, creationflags=FLAGS)
    state["busy"] = True
    status("Engine: importing...")
    bpy.app.timers.register(poll, first_interval=0.2)
    return True


def poll():
    process = state["process"]
    if process.poll() is None:
        return 0.2
    finish(process.returncode, process.stdout.read())
    return None


def finish(code, output):
    lines = [line for line in output.splitlines() if line.strip()]
    state.update(busy=False, process=None, lines=lines)
    if code != 0:
        fail("The import failed:\n" + "\n".join(lines[-8:]))
        return
    state["ok"] = True
    target = next((line.split(" -> ")[-1] for line in lines if line.startswith("converted ")), "")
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
