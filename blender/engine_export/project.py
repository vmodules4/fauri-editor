# Where a .blend belongs: the game folder above it (the one with project.ron), the export of
# this .blend (<its folder>/export/<name>.glb) and what the game's import list makes of it.
# The list is read by the engine's own command (`fauri sources --json`), not here. Running it
# takes a tenth of a second, and the link asks thirty times a second: the first answer and a
# save's are waited for, every other is the last one known, asked again on a thread once it is
# three seconds old - Blender's window never waits for it.

import json
import os
import subprocess
import threading
import time

# Game folder -> (when its list was read, the list); the games whose list a thread is reading.
_cache = {}
_asking = set()


class Place:
    def __init__(self, game, blend, sources, fauri, assets=None):
        self.game = game          # folder of project.ron and import.ron
        self.assets = assets or os.path.join(game, "assets")
        self.fauri = fauri            # the engine's command
        self.blend = blend
        name = os.path.splitext(os.path.basename(blend))[0]
        self.glb = os.path.join(os.path.dirname(blend), "export", name + ".glb")
        self.claim = os.path.splitext(self.glb)[0] + ".claim"
        # The .blend files of the list -> what they become (prefabs/<name>.bsn).
        self.targets = {key(source["blend"]): source["target"] for source in sources}
        self.source = os.path.relpath(self.glb, game).replace("\\", "/")
        self.key = key(blend)
        self.listed = self.key in self.targets


def key(path):
    return os.path.normcase(os.path.abspath(path))


def game_of(blend):
    """The game folder above `blend`, or None."""
    folder = os.path.dirname(os.path.abspath(blend))
    while True:
        if os.path.isfile(os.path.join(folder, "project.ron")):
            return folder
        parent = os.path.dirname(folder)
        if parent == folder:
            return None
        folder = parent


def find(blend, configured="", fresh=False):
    """The place of `blend`; None when no game folder is above it; an error text when the
    engine's command is missing or cannot read the game's list."""
    if not blend:
        return None
    game = game_of(blend)
    if game is None:
        return None
    exe = fauri(game, configured)
    if exe is None:
        return "The engine's command (fauri) is not found: build the hub (`cargo hub` in the editor), or set it in the add-on's preferences."
    at, listed = _cache.get(game, (0.0, None))
    if fresh or listed is None:
        listed = ask(exe, game)
        if isinstance(listed, str):
            return listed
        _cache[game] = (time.monotonic(), listed)
    elif time.monotonic() - at > 3.0 and game not in _asking:
        _asking.add(game)
        threading.Thread(target=refresh, args=(exe, game, listed), daemon=True).start()
    return Place(game, os.path.abspath(blend), listed["sources"], exe, listed.get("assets"))


def ask(exe, game):
    """The game's assets folder and sources as the engine's command lists them, or an error text."""
    flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
    done = subprocess.run([exe, "sources", game, "--json"], capture_output=True, text=True, creationflags=flags)
    if done.returncode != 0:
        return "The game's import list cannot be read:\n" + (done.stderr or done.stdout).strip()
    return json.loads(done.stdout)


def refresh(exe, game, known):
    """On a thread: the list read again; one that cannot be read leaves the known one."""
    try:
        listed = ask(exe, game)
        _cache[game] = (time.monotonic(), known if isinstance(listed, str) else listed)
    finally:
        _asking.discard(game)


def fauri(game, configured=""):
    """The engine's command: the add-on's setting, FAURI_CLI (the hub's session sets it for the
    Blender it starts), else the newest of a hub's folder (dist/Hub, editor/dist/Hub) and the
    Cargo target folders above the game."""
    exe = "fauri.exe" if os.name == "nt" else "fauri"
    for candidate in (configured, os.environ.get("FAURI_CLI")):
        if candidate and os.path.isfile(candidate):
            return candidate
    found = []
    folder = game
    while True:
        for sub in (("dist", "Hub"), ("editor", "dist", "Hub"), ("target", "release"), ("target", "debug")):
            path = os.path.join(folder, *sub, exe)
            if os.path.isfile(path):
                found.append(path)
        parent = os.path.dirname(folder)
        if parent == folder:
            break
        folder = parent
    return max(found, key=os.path.getmtime) if found else None
