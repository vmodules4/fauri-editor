# Where a .blend belongs: the game folder above it (the one with project.ron), the export of
# this .blend (<its folder>/export/<name>.glb) and what the game's import list makes of it.
# The list is read by the engine's own command (`eng sources --json`), not here; the answer is
# kept for a few seconds (the panel asks at every redraw), a save asks again.

import json
import os
import subprocess
import time

_cache = {}


class Place:
    def __init__(self, game, blend, sources, eng):
        self.game = game          # folder of project.ron and import.ron
        self.eng = eng            # the engine's command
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
    exe = eng(game, configured)
    if exe is None:
        return "The engine's command (eng) is not found: build the hub (editor/build-hub.ps1), or set it in the add-on's preferences."
    at, sources = _cache.get(game, (0.0, None))
    if fresh or sources is None or time.monotonic() - at > 3.0:
        flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        done = subprocess.run([exe, "sources", game, "--json"], capture_output=True, text=True, creationflags=flags)
        if done.returncode != 0:
            return "The game's import list cannot be read:\n" + (done.stderr or done.stdout).strip()
        _cache[game] = (time.monotonic(), json.loads(done.stdout)["sources"])
    return Place(game, os.path.abspath(blend), _cache[game][1], exe)


def eng(game, configured=""):
    """The engine's command: the add-on's setting, ENG_CLI, else the newest of the hub's folder
    (dist/Hub) and the Cargo target folders above the game."""
    exe = "eng.exe" if os.name == "nt" else "eng"
    for candidate in (configured, os.environ.get("ENG_CLI")):
        if candidate and os.path.isfile(candidate):
            return candidate
    found = []
    folder = game
    while True:
        for sub in (("dist", "Hub"), ("target", "release"), ("target", "debug")):
            path = os.path.join(folder, *sub, exe)
            if os.path.isfile(path):
                found.append(path)
        parent = os.path.dirname(folder)
        if parent == folder:
            break
        folder = parent
    return max(found, key=os.path.getmtime) if found else None
