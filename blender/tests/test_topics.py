# What Blender's add-on says is what the session reads: topics.py makes exactly the examples of
# editor/crates/fauri-session/tests/topics.json, which a test of the session reads back. Plain
# Python, no Blender needed (Blender's own Python does):
#
#   python editor/blender/tests/test_topics.py

import importlib
import json
import os
import sys
import types

HERE = os.path.dirname(os.path.abspath(__file__))
ADDON = os.path.join(HERE, "..", "engine_export")
EXAMPLES = os.path.join(HERE, "..", "..", "crates", "fauri-session", "tests", "topics.json")

# The add-on's package without its __init__ (which needs Blender).
package = types.ModuleType("engine_export")
package.__path__ = [ADDON]
sys.modules["engine_export"] = package
contract = importlib.import_module("engine_export.contract")
topics = importlib.import_module("engine_export.topics")


def main():
    with open(EXAMPLES, encoding="utf-8") as file:
        examples = json.load(file)
    made = [
        topics.select("scenes/minivan.bsn", ("k3f9a1",)),
        topics.camera("scenes/minivan.bsn", (0.5, 1.5, -2), (0, 0.25, 0, 0.75)),
        topics.dock("scenes/minivan.bsn", hwnd=1234, rect=(660, 26, 653, 787), holes=[(10, 20, 100, 200)]),
        topics.dock("scenes/minivan.bsn", hidden=True),
        topics.opened("scenes/minivan.bsn", "D:/game/art/minivan.blend"),
    ]
    failed = 0
    for mine, wanted in zip(made, examples["said"]):
        if mine != wanted:
            failed += 1
            print(f"differs:\n  made   {json.dumps(mine, sort_keys=True)}\n  wanted {json.dumps(wanted, sort_keys=True)}")
    if len(made) != len(examples["said"]):
        failed += 1
        print(f"{len(made)} made, {len(examples['said'])} examples")
    if examples["version"] != contract.SESSION_VERSION or topics.hello("x")["hello"]["version"] != contract.SESSION_VERSION:
        failed += 1
        print(f"version: examples {examples['version']}, contract {contract.SESSION_VERSION}")
    print("topics: ok" if not failed else f"topics: {failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
