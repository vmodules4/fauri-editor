# Blender's add-on linked with a project's session, end to end, without a window: a project
# made in a temporary folder (one scene, the default cube), imported by `fauri`, served by
# `fauri serve`, and the add-on in a Blender without a window connecting to it - it must be taken
# (its version of the session), say what it has open, its camera and its selection, as the
# session reads them (topics.py, fauri_session::topic).
#
#   set BLENDER=D:/Tools/fauri-hub/blender-5.2.5-windows-x64/blender.exe
#   python editor/blender/tests/test_link.py
#
# BLENDER must name the Blender to test with: the test prepares it (puts this add-on in), so it
# is never a Blender somebody works in. `fauri` and the converter are the repository's debug
# builds unless FAURI_CLI / FAURI_ASSET_IMPORT name others. Nothing outside the temporary folder is
# written but that Blender's add-ons.

import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
EXE = ".exe" if sys.platform == "win32" else ""

PROBE = r"""
import importlib, time, bpy
name = next(n for n in bpy.context.preferences.addons.keys() if n.split(".")[-1] == "engine_export")
link = importlib.import_module(name + ".link")
for _ in range(80):
    link.pump()
    if link.state["sock"] is not None:
        break
    time.sleep(0.1)
print("PROBE linked", link.state["sock"] is not None, link.state["refused"])
obj = next(o for o in bpy.context.view_layer.objects if o.get("fauri_id"))
obj.select_set(True)
bpy.context.view_layer.objects.active = obj
link.pump()
time.sleep(0.5)
print("PROBE selected", obj["fauri_id"])
"""


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def listen(port, project, heard, ready):
    """A client of the session that keeps what the others say."""
    for _ in range(50):
        try:
            sock = socket.create_connection(("127.0.0.1", port), timeout=30)
            break
        except OSError:
            time.sleep(0.2)
    else:
        ready.set()
        return
    contract = {}
    exec(open(os.path.join(REPO, "editor", "blender", "engine_export", "contract.py"), encoding="utf-8").read(), contract)
    sock.sendall((json.dumps({"hello": {"role": "test", "project": project, "version": contract["SESSION_VERSION"]}}) + "\n").encode())
    reader = sock.makefile("r", encoding="utf-8")
    try:
        for line in reader:
            event = json.loads(line)
            if event == "welcome":
                ready.set()
            elif isinstance(event, dict) and "said" in event:
                heard.append(event["said"])
    except OSError:
        pass


def main():
    blender = os.environ.get("BLENDER")
    if not blender or not os.path.isfile(blender):
        print("set BLENDER to a Blender to test with (it gets this add-on)")
        return 2
    fauri = os.environ.get("FAURI_CLI") or os.path.join(REPO, "target", "debug", "fauri" + EXE)
    converter = os.environ.get("FAURI_ASSET_IMPORT") or os.path.join(REPO, "target", "debug", "asset-import" + EXE)
    root = tempfile.mkdtemp(prefix="fauri-link-test-")
    project = os.path.join(root, "game")
    os.makedirs(os.path.join(project, "art", "scenes"))
    with open(os.path.join(project, "project.ron"), "w") as file:
        file.write('(name: "Link Test", assets: "assets")\n')
    with open(os.path.join(project, "import.ron"), "w") as file:
        file.write('(generator: "link test", blender: Some(()))\n')
    with open(os.path.join(project, "registry.json"), "w") as file:
        file.write("{}\n")
    blend = os.path.join(project, "art", "scenes", "probe.blend")
    port = free_port()
    # Its own settings (no chosen Blender of anybody's), its own port, no window on the screen.
    env = dict(os.environ, LOCALAPPDATA=os.path.join(root, "local"), FAURI_SESSION_PORT=str(port), FAURI_UNATTENDED="1", FAURI_CLI=fauri, FAURI_ASSET_IMPORT=converter)
    failed, serve = [], None
    try:
        subprocess.run([blender, "--background", "--factory-startup", "--python-expr", f"import bpy; bpy.ops.wm.save_as_mainfile(filepath={blend!r})"], env=env, check=True, capture_output=True)
        done = subprocess.run([fauri, "import", blend, "--game", project], env=env, capture_output=True, text=True)
        print("import:", (done.stdout + done.stderr).strip().splitlines()[-1:] or "-")
        serve = subprocess.Popen([fauri, "serve", project], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        heard, ready = [], threading.Event()
        threading.Thread(target=listen, args=(port, project, heard, ready), daemon=True).start()
        if not ready.wait(30):
            failed.append("the session did not take the test's client")
        with open(os.path.join(root, "probe.py"), "w") as file:
            file.write(PROBE)
        done = subprocess.run([blender, "--background", blend, "--python", os.path.join(root, "probe.py")], env=env, capture_output=True, text=True, timeout=180)
        lines = [line for line in done.stdout.splitlines() if line.startswith("PROBE")]
        print("\n".join(lines))
        if not any(line.startswith("PROBE linked True None") for line in lines):
            failed.append("the add-on was not linked:\n" + done.stdout[-1500:] + done.stderr[-1500:])
        time.sleep(1.0)
        topics = [said["topic"] for said in heard]
        print("heard:", topics)
        for wanted in ("file", "select"):
            if wanted not in topics:
                failed.append(f"the add-on said no {wanted}")
        selected = [said for said in heard if said["topic"] == "select"]
        if selected and not (selected[-1]["data"]["file"] == "scenes/probe.bsn" and len(selected[-1]["data"]["ids"]) == 1):
            failed.append(f"the selection said: {selected[-1]}")
    finally:
        if serve is not None:
            serve.terminate()
            serve.wait(10)
        shutil.rmtree(root, ignore_errors=True)
    for problem in failed:
        print("FAILED:", problem)
    print("link: ok" if not failed else f"link: {len(failed)} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
