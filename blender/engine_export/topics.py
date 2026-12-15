# What Blender says to the project's other windows, spelled as the session reads it (the
# engine's `fauri_session::topic::Topic`; a misspelt field is refused there). Each topic is made
# here and nowhere else; `editor/crates/fauri-session/tests/topics.json` holds one of each, and
# tests/test_topics.py checks these make exactly that. No `bpy`: plain values in, plain out.

from . import contract


def hello(project):
    return {"hello": {"role": "blender", "project": project, "version": contract.SESSION_VERSION}}


def say(topic, data):
    return {"say": {"topic": topic, "data": data}}


def select(file, ids):
    """The objects selected in `file`, by their lasting ids."""
    return {"topic": "select", "data": {"file": file, "ids": list(ids)}}


def camera(file, position, rotation):
    """The view moved: where it is and which way it looks, in the engine's axes."""
    return {"topic": "camera", "data": {"file": file, "position": [float(v) for v in position], "rotation": [float(v) for v in rotation]}}


def dock(file, hwnd=0, rect=None, holes=(), hidden=False):
    """Where the editor's window belongs in Blender's (no rect: hidden, or a window of its own)."""
    return {"topic": "dock", "data": {"file": file, "hidden": bool(hidden), "hwnd": int(hwnd), "rect": [int(v) for v in rect] if rect else None, "holes": [[int(v) for v in hole] for hole in holes]}}


def opened(target, blend):
    """What this Blender has open: the asset its .blend becomes (None: no source of the game)."""
    return {"topic": "file", "data": {"target": target, "blend": blend}}
