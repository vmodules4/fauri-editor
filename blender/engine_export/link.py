# Blender as one of the project's windows: a client of the project's session (the hub's, TCP
# 127.0.0.1:15703, a JSON value a line) while a game's file is open.
#
# * it says what it has open (`file`: the asset the .blend becomes), so the session knows which
#   Blender to ask;
# * `select`: the active object's id (ids.py) is said when the selection changes, and an
#   object selected in the engine's editor is selected here;
# * `camera`: the 3D view's place and direction, in the engine's axes (camera.py), said when
#   the view moves - the editor's camera follows it, and this view follows the editor's;
# * `shows`: what the editor has open and its camera's angle (the 3D view takes the same
#   lens), heard every few seconds;
# * `dock`: where the editor's window belongs inside this one (dock.py) - or that it is hidden
#   (the layout "Blender alone") - said while the editor shows this file;
# * `layout`: Alt+F7 pressed in the editor, this window goes to its next layout (layout.py);
# * `key`: the editor's key field gives an object's label a text key (texts.py), kept in the
#   object until the next save exports it.
#
# A thread connects and then reads the socket (a port nobody listens on takes half a second
# to say so: Blender's window must not wait for it); `pump` (a timer, thirty times a second)
# applies what came and says what changed. With no session it tries again every few seconds.
# `connect` and `pump` are plain functions: a script without Blender's window calls them itself.

import json
import os
import queue
import socket
import threading
import time

import bpy

from . import camera, dock, ids, layout, save, texts, topics

state = {
    "sock": None, "key": None, "inbox": queue.Queue(), "generation": 0, "tried": 0.0, "selected": None, "applied": None, "camera": None, "target": None,
    # The open file's place and when it was asked; what the editor shows and when it said so;
    # the last `dock` said and when.
    "here": None, "asked": 0.0, "editor": (None, 0.0), "dock": None, "docked": 0.0,
    # Why the session would not take this Blender (another version of it), or None.
    "refused": None,
}


def port():
    return int(os.environ.get("FAURI_SESSION_PORT", "15703"))


def send(message):
    sock = state["sock"]
    if sock is None:
        return
    try:
        sock.sendall((json.dumps(message) + "\n").encode("utf-8"))
    except OSError:
        state["sock"] = None


def say(said):
    """Says a topic (made by topics.py) to the project's other windows."""
    send({"say": said})


def dial(game, blend, target, generation):
    """On a thread: connects, says hello and what is open, then reads until the socket closes."""
    try:
        sock = socket.create_connection(("127.0.0.1", port()), timeout=0.5)
        sock.sendall((json.dumps(topics.hello(game)) + "\n").encode("utf-8"))
        answer = b""
        while not answer.endswith(b"\n"):
            answer += sock.recv(1)
        answer = json.loads(answer)
        if answer != "welcome" or state["generation"] != generation:
            if isinstance(answer, dict) and "refused" in answer:
                # Another version of the session, or the project not open there: said in the panel.
                state["refused"] = answer["refused"].get("why", "")
                print("Engine link refused:", state["refused"])
            sock.close()
            return
        state["refused"] = None
        sock.settimeout(None)
        sock.sendall((json.dumps(topics.say(**topics.opened(target, blend))) + "\n").encode("utf-8"))
    except (OSError, ValueError):
        return
    if state["generation"] != generation:
        sock.close()
        return
    state["sock"] = sock
    reader(sock, generation)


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
    """Starts connecting for the place of the open file (project.find's); `state["sock"]` is
    there once a session took it."""
    disconnect()
    state.update(key=(here.game, here.blend), target=here.targets.get(here.key), tried=time.monotonic(), selected=None, applied=None, camera=None, editor=(None, 0.0), dock=None)
    threading.Thread(target=dial, args=(here.game, here.blend, state["target"], state["generation"]), daemon=True).start()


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
    if not said:
        return
    topic, data = said.get("topic"), said.get("data") or {}
    if topic == "shows":
        state["editor"] = (data.get("file"), time.monotonic())
        if data.get("file") == state["target"]:
            camera.lens(data.get("fov"))
        if data.get("fresh"):
            # An editor just started has heard nothing: the selection and the view are said again.
            state["selected"] = state["applied"] = state["camera"] = None
        return
    if data.get("file") != state["target"]:
        return
    if topic == "select":
        found = ids.find(data.get("ids", []))
        for obj in bpy.context.view_layer.objects:
            obj.select_set(obj == found)
        bpy.context.view_layer.objects.active = found
        state["applied"] = state["selected"] = found.get(ids.KEY) if found else None
    elif topic == "layout":
        windows = bpy.context.window_manager.windows
        if len(windows) and not save.prefs().dock:
            save.prefs().dock = True  # the view comes in, beside the 3D view
        elif len(windows):
            layout.go(windows[0], data.get("to", "next"))
    elif topic == "key":
        found = ids.find(data.get("ids", []))
        if found is not None:
            texts.set_key(found, data.get("key", ""))
            save.status(f"Engine: {found.name} has the key {data.get('key', '')!r}: save to export it")
            save.redraw()
    elif topic == "camera":
        camera.look(data.get("position", []), data.get("rotation", []))
        # What was taken is not said back.
        state["camera"] = camera.view()


def release():
    """The editor's window has no place in this one any more (another file here, the link off)."""
    if state["dock"] and (state["dock"]["data"]["rect"] or state["dock"]["data"]["hidden"]):
        say(topics.dock(state["target"]))
    state["dock"] = None


def where():
    """The open file's place, asked again once a second (an answer costs some file lookups)."""
    path = bpy.data.filepath
    if state["here"] is None or state["here"][0] != path or time.monotonic() - state["asked"] > 1.0:
        state["here"] = (path, save.place() if path else None)
        state["asked"] = time.monotonic()
    return state["here"][1]


def place(window):
    """Says where the editor's window belongs in this one (dock.py), while the editor shows
    this file: when the place changes and once a second. No place: hidden in the layout
    "Blender alone", a window of its own when the view is not kept inside Blender."""
    shown, heard = state["editor"]
    if shown != state["target"] or time.monotonic() - heard > 6.0:
        dock.state["note"] = f"The editor shows {shown}" if shown else "Waiting for the engine's editor"
        state["dock"] = None
        return
    found, inside = None, save.prefs().dock
    if inside:
        area = layout.settle(window, save.prefs().start.lower())
        found = dock.place(window, area) if area is not None else None
    dock.state["note"] = "The editor's window comes here"
    message = topics.dock(state["target"], hidden=inside and found is None, **(found or {}))
    now = time.monotonic()
    if message != state["dock"] or now - state["docked"] > 1.0:
        state["dock"], state["docked"] = message, now
        say(message)


def pump():
    """One turn: connect when a game's file is open, apply what was heard, say what changed."""
    windows = bpy.context.window_manager.windows
    window = windows[0] if len(windows) else None
    if window is not None:
        dock.away(window)
    here = where()
    if here is None or isinstance(here, str) or not here.listed or not save.prefs().link:
        release()
        disconnect()
        state["key"] = None
        dock.state["note"] = "Not linked: this file is no source of a game, or the link is off"
        return
    if state["key"] != (here.game, here.blend) or (state["sock"] is None and time.monotonic() - state["tried"] > 3.0):
        release()
        connect(here)
    while not state["inbox"].empty():
        apply(state["inbox"].get())
    if state["sock"] is None:
        dock.state["note"] = state["refused"] or "Open the project in the hub: the game's picture shows here"
        return
    active = bpy.context.view_layer.objects.active
    selected = active.get(ids.KEY) if active is not None and active.select_get() else None
    if selected != state["selected"]:
        state["selected"] = selected
        if selected != state["applied"]:
            say(topics.select(state["target"], [selected] if selected else []))
        state["applied"] = None
    seen = camera.view()
    if seen is not None and seen != state["camera"]:
        state["camera"] = seen
        say(topics.camera(state["target"], seen[0], seen[1]))
    if dock.WINDOWS and window is not None:
        place(window)


def tick():
    try:
        pump()
    except Exception as error:  # a timer that raises is dropped: the link must outlive one bad turn
        print("Engine link:", repr(error))
    return 0.03
