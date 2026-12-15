# Makes a Blender ready for the engine, without its window (the hub runs it: fauri-session,
# toolchain.rs):
#
#   blender --background --python editor/blender/setup_blender.py -- <engine_export folder> <fauri executable> [<Skein zip>]
#
# * Engine Export: this build's files copied into Blender's own extensions folder (so the
#   add-on is never older than the hub) and turned on, with the `fauri` it calls;
# * Skein: installed from the zip when Blender has none ("SKEIN MISSING" and exit code 3 when
#   it has none and no zip is given), and turned on.
#
# Prints PREPARED when all is done.

import os
import shutil
import sys

import addon_utils
import bpy

args = sys.argv[sys.argv.index("--") + 1:]
source, fauri = args[0], args[1]
skein_zip = args[2] if len(args) > 2 else ""

repo = bpy.utils.user_resource("EXTENSIONS", path="user_default", create=True)

# The copy this Blender started with is turned off and forgotten: its modules (an older
# contract.py among them) must not stand in for the new files.
ENGINE = "bl_ext.user_default.engine_export"
if ENGINE in bpy.context.preferences.addons:
    addon_utils.disable(ENGINE, default_set=False)
for name in [name for name in sys.modules if name == ENGINE or name.startswith(ENGINE + ".")]:
    del sys.modules[name]

target = os.path.join(repo, "engine_export")
os.makedirs(target, exist_ok=True)
for name in os.listdir(target):
    if name.endswith(".py") and not os.path.isfile(os.path.join(source, name)):
        os.remove(os.path.join(target, name))
for name in os.listdir(source):
    if name.endswith((".py", ".toml")):
        shutil.copyfile(os.path.join(source, name), os.path.join(target, name))

if not os.path.isdir(os.path.join(repo, "bevy_skein")):
    if not os.path.isfile(skein_zip):
        print("SKEIN MISSING")
        sys.exit(3)
    bpy.ops.extensions.package_install_files(filepath=skein_zip, repo="user_default", enable_on_install=True)

addon_utils.modules_refresh()
for module in ("bl_ext.user_default.bevy_skein", ENGINE):
    addon_utils.enable(module, default_set=True, persistent=True)
    if module not in bpy.context.preferences.addons:
        raise SystemExit(f"{module} did not turn on")
if fauri:
    bpy.context.preferences.addons[ENGINE].preferences.fauri = fauri
bpy.ops.wm.save_userpref()
print("PREPARED")
