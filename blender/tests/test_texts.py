# The add-on's reading of a game's text tables (engine_export/ftl.py): the source language and
# tables of locales.ron, the plain texts of keys, the search of the key field, and the key kept
# as text. Plain Python, no Blender needed:
#
#   python editor/blender/tests/test_texts.py

import importlib
import os
import sys
import tempfile
import types

HERE = os.path.dirname(os.path.abspath(__file__))
ADDON = os.path.join(HERE, "..", "engine_export")

# The add-on's package without its __init__ (which needs Blender).
package = types.ModuleType("engine_export")
package.__path__ = [ADDON]
sys.modules["engine_export"] = package
ftl = importlib.import_module("engine_export.ftl")

MANIFEST = """// The game's languages.
(
    source: "en",
    languages: [(id: "en", name: "English"), (id: "ru", name: "Русский")],
    // menu: the main menu
    tables: ["menu", "hud"],
    sheet: "https://example.com/a//b",
)
"""
MENU = """### The main menu.

# max: 12
menu-play = Play
    .tooltip = Start a new game
-game = Demo
menu-title = { -game }
menu-long =
    Two lines
    of text
menu-quit = Quit
"""


def check(name, got, wanted):
    if got != wanted:
        raise SystemExit(f"{name}:\n  got    {got!r}\n  wanted {wanted!r}")


def main():
    with tempfile.TemporaryDirectory() as assets:
        os.makedirs(os.path.join(assets, "locales", "en"))
        for name, text in (("locales.ron", MANIFEST), (os.path.join("en", "menu.ftl"), MENU), (os.path.join("en", "hud.ftl"), "hud-left = { $n } left\nmenu-quit = Twice\n")):
            with open(os.path.join(assets, "locales", name), "w", encoding="utf-8") as file:
                file.write(text)
        check("manifest", ftl.manifest(assets), ("en", ["menu", "hud"]))
        found = ftl.keys(assets)
        check("keys", found, {
            "menu-play": ("menu", "Play"),
            "menu-play.tooltip": ("menu", "Start a new game"),
            "menu-title": ("menu", None),
            "menu-long": ("menu", None),
            "menu-quit": ("menu", "Quit"),
            "hud-left": ("hud", None),
        })
        check("search key", ftl.search(found, "menu-play"), ["menu-play", "menu-play.tooltip"])
        check("search text", ftl.search(found, "new GAME"), ["menu-play.tooltip"])
        check("search table", ftl.search(found, "hud"), ["hud-left"])
        check("no texts", ftl.keys(os.path.join(assets, "nothing")), {})
    component = "fauri_locale_core::localized::Localized { key: " + ftl.quote('say "hi"\\now') + " }"
    check("quote", ftl.key_of(component), 'say "hi"\\now')
    check("no key", ftl.key_of("fauri_locale_core::localized::Localized"), None)
    print("texts: ok")


main()
