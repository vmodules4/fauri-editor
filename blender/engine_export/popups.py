# Where Blender shows something over its areas - a menu, a popover, a tooltip - so the editor's
# window inside Blender's (dock.py) can make room for it. Python does not tell where the
# popups are: they are read from Blender's own memory (Windows), at offsets found from what
# Python does tell (`calibrate`: a screen's areas, a region's rectangle), with reads that fail
# instead of crashing. Where Blender's memory does not look as expected nothing is found, and
# a popup over the editor's window stays hidden behind it.

import ctypes
import sys
import time

import bpy

state = {"offsets": None, "tried": 0.0, "failed": False}
# The Blender versions this was checked on (major, minor): another may keep its memory otherwise.
CHECKED = ((5, 2),)


def problem():
    """Why menus over the engine's view may hide behind it, for the panel; None when all is well."""
    if state["failed"]:
        return "Blender's menus are not found here: one over the engine view hides behind it"
    if tuple(bpy.app.version[:2]) not in CHECKED:
        return f"Blender {bpy.app.version_string} is untested: menus over the engine view may hide behind it"
    return None

if sys.platform == "win32":
    from ctypes import wintypes

    kernel32 = ctypes.WinDLL("kernel32")
    kernel32.GetCurrentProcess.restype = wintypes.HANDLE
    kernel32.ReadProcessMemory.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]


def read(address, kind, count):
    """`count` values of the ctypes type `kind` at `address` of this process, or None."""
    values = (kind * count)()
    done = ctypes.c_size_t()
    if not address or not kernel32.ReadProcessMemory(kernel32.GetCurrentProcess(), ctypes.c_void_p(address), values, ctypes.sizeof(values), ctypes.byref(done)):
        return None
    return list(values)


def calibrate(screen):
    """Where a screen keeps its popups (the list after its areas') and where a region keeps its
    rectangle, as byte offsets; None when Blender's memory does not look as expected."""
    areas = screen.areas
    pointers = read(screen.as_pointer(), ctypes.c_uint64, 120) or read(screen.as_pointer(), ctypes.c_uint64, 64) or []
    first, last = areas[0].as_pointer(), areas[-1].as_pointer()
    lists = [8 * (index + 2) for index in range(len(pointers) - 3) if (pointers[index], pointers[index + 1]) == (first, last)]
    rects = None
    for area in areas:
        for region in area.regions:
            if region.x > 0 and region.y > 0 and region.width > 1 and region.height > 1:
                numbers = read(region.as_pointer(), ctypes.c_int32, 160) or []
                box = [region.x, region.x + region.width - 1, region.y, region.y + region.height - 1]
                found = {4 * index for index in range(len(numbers) - 3) if numbers[index:index + 4] == box}
                rects = found if rects is None else rects & found
    if len(lists) != 1 or not rects:
        return None
    return lists[0], min(rects)


def over(window):
    """The rectangles (xmin, xmax, ymin, ymax, from the window's bottom left) of what Blender
    shows over its areas now: menus, popovers, tooltips."""
    if not state["offsets"]:
        if time.monotonic() - state["tried"] < 5.0:
            return []
        state["tried"] = time.monotonic()
        state["offsets"] = calibrate(window.screen)
        state["failed"] = not state["offsets"]
        if not state["offsets"]:
            return []
    at_list, at_rect = state["offsets"]
    head = read(window.screen.as_pointer() + at_list, ctypes.c_uint64, 1)
    region, found = (head[0] if head else 0), []
    while region and len(found) < 16:
        rect = read(region + at_rect, ctypes.c_int32, 4)
        if rect is None:
            break
        if not (-16384 <= rect[0] <= rect[1] <= 32768 and -16384 <= rect[2] <= rect[3] <= 32768):
            # Not a rectangle: the offsets are wrong for this Blender after all.
            state["failed"], state["offsets"] = True, None
            return []
        found.append(rect)
        following = read(region, ctypes.c_uint64, 1)
        region = following[0] if following else 0
    return found
