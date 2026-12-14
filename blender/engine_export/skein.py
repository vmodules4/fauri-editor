# Skein (the add-on that keeps Bevy components on Blender's objects) is reached through one door:
# it keys a component's values by a hash of its type path (`hash_over_64`), and where Skein's
# module lives depends on the repository it was installed from (`bl_ext.user_default.bevy_skein`
# when the hub installed it). It is found by the name it is enabled under.

import importlib

import bpy

_found = {}


def module():
    """Skein's `property_groups` module, or None when Skein is not enabled."""
    if "module" not in _found:
        names = [name for name in bpy.context.preferences.addons.keys() if name.split(".")[-1] == "bevy_skein"]
        try:
            _found["module"] = importlib.import_module(names[0] + ".property_groups") if names else None
        except ImportError:
            _found["module"] = None
    return _found["module"]


def hash_over_64(type_path):
    """The name Skein keeps the values of a component of `type_path` under."""
    found = module()
    if found is None:
        raise RuntimeError("Skein (bevy_skein) is not enabled in this Blender")
    return found.hash_over_64(type_path)


def enabled():
    return module() is not None
