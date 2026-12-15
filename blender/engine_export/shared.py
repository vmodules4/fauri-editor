# The game's shared materials: a material more than one .blend uses lives once, in the game's
# art/materials.blend, and is linked into each file that uses it. Changed there, it changes for
# every file (the session imports again each file that links it); a file cannot change it on its
# own, so two files never make the game's material file differently.
#
# In a file, the panel's Share moves the selected object's material into the library and links
# it back here; when the library already has a material of that name, Share drops this file's
# own copy and links the library's instead. Open Library starts a Blender on the library: its
# materials are edited there, and the files that link them read it again once it is saved.

import os
import subprocess
import tempfile

import bpy

from .contract import MATERIALS_LIBRARY

JOB = os.path.join(os.path.dirname(__file__), "library_job.py")
FLAGS = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
# The library's file time, and its material names then; the time this file read it last.
state = {"stamp": None, "names": set(), "read": None}


def path(game):
    return os.path.join(game, *MATERIALS_LIBRARY.split("/"))


def same(one, other):
    return os.path.normcase(os.path.abspath(one)) == os.path.normcase(os.path.abspath(other))


def is_library(game, blend=None):
    """The open file (or `blend`) is the game's library of materials."""
    blend = blend or bpy.data.filepath
    return bool(blend) and same(blend, path(game))


def stamp(game):
    file = path(game)
    return os.path.getmtime(file) if os.path.isfile(file) else None


def names(game):
    """The names of the library's materials (read again only after it changed)."""
    now = stamp(game)
    if now != state["stamp"]:
        state.update(stamp=now, names=set())
        if now is not None:
            with bpy.data.libraries.load(path(game)) as (source, _):
                state["names"] = set(source.materials)
    return state["names"]


def of_library(material, game):
    """The material is the library's: linked from it, or an override of one linked from it."""
    if material.override_library is not None and material.override_library.reference is not None:
        material = material.override_library.reference
    return material.library is not None and same(bpy.path.abspath(material.library.filepath), path(game))


def put(materials, game):
    """The materials (this file's own) are copied into the library; an error text, or None."""
    fd, temp = tempfile.mkstemp(suffix=".blend")
    os.close(fd)
    try:
        bpy.data.libraries.write(temp, set(materials), path_remap="ABSOLUTE", compress=False)
        # With this Blender's add-ons: Skein keeps the materials' components.
        command = [bpy.app.binary_path, "--background", "--python-exit-code", "1", "--python", JOB, "--", path(game), temp] + [material.name for material in materials]
        done = subprocess.run(command, capture_output=True, text=True, creationflags=FLAGS)
        if done.returncode != 0 or "SHARED" not in done.stdout:
            lines = [line for line in (done.stdout + done.stderr).splitlines() if line.strip()]
            return "The library was not written:\n" + "\n".join(lines[-6:])
        return None
    finally:
        os.remove(temp)


def use(wanted, game):
    """This file's materials of those names give way to the library's, linked here; the names
    the library lacks."""
    with bpy.data.libraries.load(path(game), link=True, relative=True) as (source, target):
        target.materials = [name for name in wanted if name in source.materials]
    linked = {material.name: material for material in target.materials if material is not None}
    for name, material in linked.items():
        for own in [one for one in bpy.data.materials if one.name == name and one.library is None and one.override_library is None]:
            own.user_remap(material)
            bpy.data.materials.remove(own)
    return [name for name in wanted if name not in linked]


def share(materials, game):
    """The materials become the library's: the ones it lacks are put there first; an error
    text, or None."""
    known = names(game)
    missing = [material for material in materials if material.name not in known]
    if missing:
        error = put(missing, game)
        if error:
            return error
    wanted = [material.name for material in materials]
    left = use(wanted, game)
    return f"The library has no {', '.join(left)} after all" if left else None


def reload(game):
    """The library changed on disk (saved in another Blender): this file reads it again; True
    when it did."""
    now = stamp(game)
    if now == state["read"]:
        return False
    first = state["read"] is None
    state["read"] = now
    if first or now is None:
        return False
    for library in bpy.data.libraries:
        if same(bpy.path.abspath(library.filepath), path(game)):
            library.reload()
            return True
    return False
