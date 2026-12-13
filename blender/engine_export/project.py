# Where a .blend belongs: the game folder above it (the one with import.ron), its assets folder
# (project.ron's `assets`), the export of this .blend (art/export/<name>.glb) and whether the
# import list's `blender` section converts it.

import os
import re


class Place:
    def __init__(self, game, assets, source, listed):
        self.game = game          # folder of import.ron and project.ron
        self.assets = assets      # absolute assets folder
        self.source = source      # the export, relative to `game` (forward slashes)
        self.listed = listed      # the import list converts it

    @property
    def glb(self):
        return os.path.join(self.game, *self.source.split("/"))


def find(blend):
    """The place of `blend`, or None when no game folder (import.ron) is above it."""
    if not blend:
        return None
    folder = os.path.dirname(os.path.abspath(blend))
    while True:
        if os.path.isfile(os.path.join(folder, "import.ron")):
            break
        parent = os.path.dirname(folder)
        if parent == folder:
            return None
        folder = parent
    name = os.path.splitext(os.path.basename(blend))[0]
    art = os.path.relpath(os.path.dirname(os.path.abspath(blend)), folder).replace("\\", "/")
    source = f"{art}/export/{name}.glb" if art != "." else f"export/{name}.glb"
    with open(os.path.join(folder, "import.ron"), encoding="utf-8") as file:
        listed = f'source: "{source}"' in file.read()
    return Place(folder, os.path.join(folder, assets_of(folder)), source, listed)


def assets_of(game):
    path = os.path.join(game, "project.ron")
    if os.path.isfile(path):
        with open(path, encoding="utf-8") as file:
            found = re.search(r'assets:\s*"([^"]+)"', file.read())
            if found:
                return found.group(1)
    return "assets"


def converter(game, configured):
    """The converter executable: the add-on's setting, ENG_ASSET_IMPORT, beside the hub, or the
    newest build in a Cargo target folder above the game."""
    exe = "asset-import.exe" if os.name == "nt" else "asset-import"
    for candidate in (configured, os.environ.get("ENG_ASSET_IMPORT")):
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


def jobs(game):
    """The `blender` section of the game's import list: (source, target) pairs."""
    with open(os.path.join(game, "import.ron"), encoding="utf-8") as file:
        text = file.read()
    at = text.find("blender:")
    if at < 0:
        return []
    return re.findall(r'source:\s*"([^"]+)",\s*target:\s*"([^"]+)"', text[at:])


def blend_of(game, source):
    """The .blend whose export `source` is (art/export/<name>.glb -> art/<name>.blend)."""
    parts = source.split("/")
    if len(parts) < 2 or parts[-2] != "export":
        return None
    return os.path.normcase(os.path.abspath(os.path.join(game, *parts[:-2], os.path.splitext(parts[-1])[0] + ".blend")))
