# The engine's view inside Blender's window (Windows): one of the window's areas is the view's
# place, and the engine's editor puts its own window there, as a child of Blender's - one
# window instead of two. The link (`link`) says the place; the editor does the rest.
#
# * The area (layout.py): an Image Editor without its header - nothing of Blender's is drawn
#   there. Which layout the window has - Blender alone, the view beside the 3D view, the view
#   over the whole window - is the person's choice (Alt+F7).
# * The place (`place`): Blender's window (its handle) and the area's rectangle in the window's
#   pixels, from the top left.
# * The popups (popups.py): a menu, a popover or a tooltip Blender draws over the area would
#   be hidden behind the editor's window, so their rectangles are said too and the editor
#   cuts them out of its window.

import ctypes
import os
import sys

import bpy

from . import layout, popups

WINDOWS = sys.platform == "win32"
state = {"hwnd": None, "away": False, "note": "", "hint": None}

if WINDOWS:
    from ctypes import wintypes

    user32 = ctypes.WinDLL("user32")
    ENUM = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = [ENUM, wintypes.LPARAM]
    user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    user32.IsWindow.argtypes = [wintypes.HWND]
    user32.IsWindowVisible.argtypes = [wintypes.HWND]
    user32.GetWindow.argtypes = [wintypes.HWND, wintypes.UINT]
    user32.GetWindow.restype = wintypes.HWND
    user32.GetClientRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
    user32.GetWindowLongPtrW.argtypes = [wintypes.HWND, ctypes.c_int]
    user32.GetWindowLongPtrW.restype = ctypes.c_ssize_t
    user32.SetWindowLongPtrW.argtypes = [wintypes.HWND, ctypes.c_int, ctypes.c_ssize_t]
    user32.SetWindowLongPtrW.restype = ctypes.c_ssize_t
    user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.UINT]

GWL_STYLE, WS_CLIPCHILDREN = -16, 0x02000000
SWP_NOSIZE, SWP_NOMOVE, SWP_NOZORDER, SWP_NOACTIVATE, SWP_FRAMECHANGED = 0x0001, 0x0002, 0x0004, 0x0010, 0x0020


def handle(window):
    """Blender's main window as Windows knows it: this process's own, with no owner (the
    Preferences and the file browser are owned), of the size Blender says."""
    if state["hwnd"] and user32.IsWindow(state["hwnd"]):
        return state["hwnd"]
    found = []

    def each(hwnd, _):
        pid, name = wintypes.DWORD(), ctypes.create_unicode_buffer(64)
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        user32.GetClassNameW(hwnd, name, 64)
        if pid.value == os.getpid() and name.value == "GHOST_WindowClass" and user32.IsWindowVisible(hwnd) and not user32.GetWindow(hwnd, 4):
            found.append(hwnd)
        return True

    user32.EnumWindows(ENUM(each), 0)

    def fits(hwnd):
        rect = wintypes.RECT()
        user32.GetClientRect(hwnd, ctypes.byref(rect))
        return (rect.right, rect.bottom) == (window.width, window.height)

    state["hwnd"] = next((hwnd for hwnd in found if fits(hwnd)), found[0] if found else None)
    return state["hwnd"]


def away(window):
    """An unattended Blender (`FAURI_UNATTENDED`: a test beside somebody's work) goes far off the
    screen: Blender itself keeps a window on the screen whatever place it is started at."""
    if state["away"] or not WINDOWS or not os.environ.get("FAURI_UNATTENDED"):
        return
    hwnd = handle(window)
    if hwnd:
        user32.SetWindowPos(hwnd, None, -20000, -20000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)
        state["away"] = True


def place(window, area):
    """The handle of Blender's window, the area's rectangle in it ([left, top, width, height]
    from the top left) and the popups over it (the same, from the rectangle's own corner)."""
    hwnd = handle(window)
    region = next((region for region in area.regions if region.type == "WINDOW"), None)
    if not hwnd or region is None or region.width < 8 or region.height < 8:
        return None
    style = user32.GetWindowLongPtrW(hwnd, GWL_STYLE)
    if not style & WS_CLIPCHILDREN:
        # Blender must not draw over a window inside its own.
        user32.SetWindowLongPtrW(hwnd, GWL_STYLE, style | WS_CLIPCHILDREN)
        user32.SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED)
    left, top = region.x, window.height - region.y - region.height
    holes = []
    for xmin, xmax, ymin, ymax in popups.over(window):
        x0, y0 = max(xmin - left, 0), max(window.height - 1 - ymax - top, 0)
        x1, y1 = min(xmax + 1 - left, region.width), min(window.height - ymin - top, region.height)
        if x1 > x0 and y1 > y0:
            holes.append([x0, y0, x1 - x0, y1 - y0])
    return {"hwnd": hwnd, "rect": [left, top, region.width, region.height], "holes": holes}


def hint():
    """The view's area while the editor's window is not in it: what belongs there."""
    area = bpy.context.area
    if area is None or not layout.is_view(area):
        return
    import blf

    scale = bpy.context.preferences.system.ui_scale
    for row, (text, size, shade) in enumerate((("Engine view", 15, 0.8), (state["note"], 12, 0.55))):
        blf.size(0, size * scale)
        blf.color(0, shade, shade, shade, 1.0)
        blf.position(0, 16 * scale, area.height - (30 + 22 * row) * scale, 0)
        blf.draw(0, text)


def register():
    if not bpy.app.background:
        state["hint"] = bpy.types.SpaceImageEditor.draw_handler_add(hint, (), "WINDOW", "POST_PIXEL")


def unregister():
    if state["hint"] is not None:
        bpy.types.SpaceImageEditor.draw_handler_remove(state["hint"], "WINDOW")
        state["hint"] = None
