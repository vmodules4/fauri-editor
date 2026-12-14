# Blender as one of the project's windows: a client of the project's session (the hub's, TCP
# 127.0.0.1:15703, a JSON value a line) while a game's file is open.
#
# * it says what it has open (`file`: the asset the .blend becomes), so the session knows which
#   Blender to ask;
# * `select`: the active object's id (ids.py) is said when the selection changes, and an
#   object selected in the engine's editor is selected here;
# * `camera`: the 3D view's place and direction, in the engine's axes (Y up), said when the
#   view moves - the editor's camera follows it.
#
# The socket is read by a thread; `pump` (a timer, ten times a second) applies what came and
# says what changed. With no session it tries again every few seconds. `connect` and `pump`
# are plain functions: a script without Blender's window calls them itself.

import json
import math
import os
import queue
import socket
import threading
import time

import bpy
from mathutils import Quaternion

from . import ids, save

# Blender's axes (Z up) -> the engine's (Y up): a quarter turn about X.
TO_ENGINE = Quaternion((1.0, 0.0, 0.0), -math.pi / 2.0)
state = {"sock": None, "key": None, "inbox": queue.Queue(), "generation": 0, "tried": 0.0, "selected": None, "applied": None, "camera": None, "target": None}


def port():
    return int(os.environ.get("ENG_SESSION_PORT", "15703"))


def send(message):
    sock = state["sock"]
    if sock is None:
        return
    try:
        sock.sendall((json.dumps(message) + "\n").encode("utf-8"))
    except OSError:
        state["sock"] = None


def say(topic, data):
    send({"say": {"topic": topic, "data": data}})


def reader(sock, generation):
    try:
        for line in sock.makefile("r", encoding="utf-8"):
            if state["generation"] != generation:
                break
            state["inbox"].put(json.loads(line))
    except (OSError, ValueError):
        pass
    if state["generation"] == generation:
        state["sock"] = None


def connect(here):
    """Connects for the place of the open file (project.find's); True when a session took it."""
    disconnect()
    state.update(key=(here.game, here.blend), target=here.targets.get(here.key), tried=time.monotonic(), selected=None, applied=None, camera=None)
    try:
        sock = socket.create_connection(("127.0.0.1", port()), timeout=0.5)
        sock.sendall((json.dumps({"hello": {"role": "blender", "project": here.game}}) + "\n").encode("utf-8"))
        answer = b""
        while not answer.endswith(b"\n"):
            answer += sock.recv(1)
        if json.loads(answer) != "welcome":
            sock.close()
            return False
        sock.settimeout(None)
    except (OSError, ValueError):
        return False
    state["sock"] = sock
    threading.Thread(target=reader, args=(sock, state["generation"]), daemon=True).start()
    say("file", {"target": state["target"], "blend": here.blend})
    return True


def disconnect():
    state["generation"] += 1
    if state["sock"] is not None:
        try:
            state["sock"].close()
        except OSError:
            pass
    state["sock"] = None


def apply(event):
    said = event.get("said") if isinstance(event, dict) else None
    if not said or said.get("topic") != "select" or said["data"].get("file") != state["target"]:
        return
    found = ids.find(said["data"].get("ids", []))
    for obj in bpy.context.view_layer.objects:
        obj.select_set(obj == found)
    bpy.context.view_layer.objects.active = found
    state["applied"] = state["selected"] = found.get(ids.KEY) if found else None


def view():
    """The first 3D view's place and direction in the engine's axes, or None."""
    for window in bpy.context.window_manager.windows:
        for area in window.screen.areas:
            if area.type == "VIEW_3D" and area.spaces.active.region_3d:
                eye = area.spaces.active.region_3d.view_matrix.inverted()
                position, rotation = TO_ENGINE @ eye.to_translation(), TO_ENGINE @ eye.to_quaternion()
                return [round(n, 4) for n in position], [round(n, 5) for n in (rotation.x, rotation.y, rotation.z, rotation.w)]
    return None


def pump():
    """One turn: connect when a game's file is open, apply what was heard, say what changed."""
    here = save.place() if bpy.data.filepath else None
    if here is None or isinstance(here, str) or not here.listed or not save.prefs().link:
        disconnect()
        state["key"] = None
        return
    if state["key"] != (here.game, here.blend) or (state["sock"] is None and time.monotonic() - state["tried"] > 3.0):
        connect(here)
    while not state["inbox"].empty():
        apply(state["inbox"].get())
    if state["sock"] is None:
        return
    active = bpy.context.view_layer.objects.active
    selected = active.get(ids.KEY) if active is not None and active.select_get() else None
    if selected != state["selected"]:
        state["selected"] = selected
        if selected != state["applied"]:
            say("select", {"file": state["target"], "ids": [selected] if selected else []})
        state["applied"] = None
    seen = view()
    if seen is not None and seen != state["camera"]:
        state["camera"] = seen
        say("camera", {"file": state["target"], "position": seen[0], "rotation": seen[1]})


def tick():
    try:
        pump()
    except Exception as error:  # a timer that raises is dropped: the link must outlive one bad turn
        print("Engine link:", repr(error))
    return 0.1
