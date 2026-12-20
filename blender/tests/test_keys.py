# A label's text key through Blender and back, without a window: a scene written as text with
# a keyed label and a label with its own text is made a .blend (import_bsn.py: the key comes
# in), the add-on gives the second label a key and a new text object one through the panel's
# field (texts.py), and `fauri import` exports the file: the scene has `Localized` with each key.
#
#   set BLENDER=D:/Tools/eng-hub/blender-5.2.5-windows-x64/blender.exe
#   set FAURI_TOOLS_DIR=D:/Tools/eng-hub
#   python blender/tests/test_keys.py
#
# BLENDER must name a Blender nobody works in: `fauri import` puts this repository's add-on in.
# `fauri`, the converter and the editor (which writes the game's registry.json) are the debug
# builds of the target folder unless FAURI_CLI, FAURI_ASSET_IMPORT, FAURI_EDITOR name others.

import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))
EXE = ".exe" if sys.platform == "win32" else ""

SCENE = """#Menu
bevy_ecs::hierarchy::Children [
    #Play
    fauri_ui_core::text::Label3d {
        text: "",
        size: 0.1,
    }
    fauri_locale_core::localized::Localized {
        key: "menu-play",
    }
    ,
    #Quit
    fauri_ui_core::text::Label3d {
        text: "Quit",
        size: 0.1,
    }
]
"""

PROBE = r"""
import importlib, bpy
name = next(n for n in bpy.context.preferences.addons.keys() if n.split(".")[-1] == "engine_export")
texts = importlib.import_module(name + ".texts")
for obj in bpy.data.objects:
    print("PROBE object", obj.name, obj.type, [key for key in obj.keys()], [item.selected_type_path for item in getattr(obj, "skein_two", [])])
play, leave = bpy.data.objects["Play"], bpy.data.objects["Quit"]
print("PROBE play", texts.is_label(play), repr(texts.get_key(play)))
print("PROBE quit", texts.is_label(leave), repr(texts.get_key(leave)))
texts.set_key(leave, "menu-quit")
curve = bpy.data.curves.new("Sign", "FONT")
sign = bpy.data.objects.new("Sign", curve)
play.users_collection[0].objects.link(sign)
sign["bsn:fauri_ui_core::text::Label3d"] = "fauri_ui_core::text::Label3d { size: 0.1 }"
sign.fauri_text_key = "menu-play"
print("PROBE sign", repr(texts.get_key(sign)), repr(sign.data.body))
print("PROBE search", [key for key, _ in texts._search(None, None, "qui")])
bpy.ops.wm.save_mainfile()
"""


def build(name, env_name):
    found = os.environ.get(env_name)
    if found:
        return found
    for target in (os.path.join(REPO, "..", "target"), os.path.join(REPO, "target")):
        path = os.path.abspath(os.path.join(target, "debug", name + EXE))
        if os.path.isfile(path):
            return path
    raise SystemExit(f"no {name}{EXE}: build it, or name it in {env_name}")


def keys_of(scene):
    """Entity name -> its key, from a .bsn text."""
    out = {}
    for part in re.split(r"\n\s*#", scene)[1:]:
        name = part.split("\n", 1)[0].strip().strip('"')
        found = re.search(r"Localized \{\s*key: \"([^\"]*)\"", part)
        out[name] = found.group(1) if found else None
    return out


def main():
    blender = os.environ.get("BLENDER")
    if not blender or not os.path.isfile(blender):
        print("set BLENDER to a Blender to test with (it gets this add-on)")
        return 2
    fauri, converter, editor = build("fauri", "FAURI_CLI"), build("asset-import", "FAURI_ASSET_IMPORT"), build("fauri-editor", "FAURI_EDITOR")
    root = tempfile.mkdtemp(prefix="fauri-keys-test-")
    game = os.path.join(root, "game")
    files = {
        "project.ron": '(name: "Keys Test", assets: "assets", folders: ["scenes"])\n',
        "import.ron": '(generator: "keys test", blender: Some(()))\n',
        "assets/locales/locales.ron": '(source: "en", languages: [(id: "en", name: "English")], tables: ["menu"])\n',
        "assets/locales/en/menu.ftl": "menu-play = Play\nmenu-quit = Quit\n",
        "assets/source/menu.bsn": SCENE,
    }
    for name, text in files.items():
        os.makedirs(os.path.dirname(os.path.join(game, name)), exist_ok=True)
        with open(os.path.join(game, name), "w", encoding="utf-8", newline="\n") as file:
            file.write(text)
    blend = os.path.join(game, "art", "scenes", "menu.blend")
    os.makedirs(os.path.dirname(blend))
    env = dict(os.environ, FAURI_UNATTENDED="1", FAURI_CLI=fauri, FAURI_ASSET_IMPORT=converter, BLENDER=blender)
    failed = []
    try:
        run = lambda *args, **more: subprocess.run(list(args), env=more.pop("env", env), capture_output=True, text=True, timeout=600, **more)
        # The game's types (with Label3d and Localized), the add-on put into that Blender.
        run(editor, "--project", game, "--registry", "--background", "--mute")
        run(blender, "--background", "--factory-startup", "--python-expr", f"import bpy; bpy.ops.wm.save_as_mainfile(filepath={blend!r})")
        done = run(fauri, "import", blend, "--game", game)
        print("first import:", (done.stdout + done.stderr).strip().splitlines()[-1:] or "-")
        job = dict(env, FAURI_SESSION_JOB="1")  # no export on save
        done = run(blender, "--background", "--python", os.path.join(REPO, "blender", "import_bsn.py"), "--", os.path.join(game, "assets"), "source/menu.bsn", blend, env=job)
        print("import_bsn:", [line for line in done.stdout.splitlines() if line.startswith(("note", "SAVED"))])
        if "SAVED" not in done.stdout:
            failed.append("import_bsn.py:\n" + done.stdout[-1500:] + done.stderr[-1500:])
        with open(os.path.join(root, "probe.py"), "w") as file:
            file.write(PROBE)
        done = run(blender, "--background", blend, "--python", os.path.join(root, "probe.py"), env=job)
        lines = [line for line in done.stdout.splitlines() if line.startswith("PROBE")]
        print("\n".join(lines))
        for wanted in ("PROBE play True 'menu-play'", "PROBE quit True None", "PROBE sign 'menu-play' 'Play'", "PROBE search ['menu-quit']"):
            if wanted not in lines:
                failed.append(f"wanted {wanted!r}:\n" + done.stdout[-2000:] + done.stderr[-1500:])
        done = run(fauri, "import", blend, "--game", game)
        print("export:", (done.stdout + done.stderr).strip().splitlines()[-1:] or "-")
        with open(os.path.join(game, "assets", "scenes", "menu.bsn"), encoding="utf-8") as file:
            exported = keys_of(file.read())
        print("exported keys:", exported)
        for name, key in (("Play", "menu-play"), ("Quit", "menu-quit"), ("Sign", "menu-play")):
            if exported.get(name) != key:
                failed.append(f"{name}: exported key {exported.get(name)!r}, wanted {key!r}")
    finally:
        shutil.rmtree(root, ignore_errors=True)
    for problem in failed:
        print("FAILED:", problem)
    print("keys: ok" if not failed else f"keys: {len(failed)} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
