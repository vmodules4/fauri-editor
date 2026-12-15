# The layouts of the engine's view in Blender's window, switched round with Alt+F7 (in Blender
# or in the view) and from the Engine panel:
#
#   blender - Blender alone: no view, the editor's window is hidden;
#   split   - the view beside the 3D view, in an area of its own;
#   view    - that area maximised: the view fills the window.
#
# The view's area is an Image Editor without its header: nothing of Blender's is drawn there,
# the editor's window goes over it (dock.py). `split` makes it by halving the window's largest
# 3D view, `view` maximises it the way Ctrl+Space does (and comes back the same way).
#
# The choice is kept on the screen (`fauri_layout`, saved with the file's layout). A screen that
# has none yet gets the add-on's "Layout on open"; an area closed or made by hand is a choice.

import bpy

MARK = "fauri_layout"
ORDER = ("blender", "split", "view")


def is_view(area):
    return area.type == "IMAGE_EDITOR" and not area.spaces.active.show_region_header


def find(screen):
    """The view's area of that screen, or None."""
    return next((area for area in screen.areas if is_view(area)), None)


def make(window):
    """Splits the window's largest 3D view; the right half becomes the view's area."""
    screen = window.screen
    views = [area for area in screen.areas if area.type == "VIEW_3D"]
    if not views:
        return None
    source = max(views, key=lambda area: area.width * area.height)
    before = {area.as_pointer() for area in screen.areas}
    region = next(region for region in source.regions if region.type == "WINDOW")
    with bpy.context.temp_override(window=window, screen=screen, area=source, region=region):
        bpy.ops.screen.area_split(direction="VERTICAL", factor=0.5)
    halves = [area for area in screen.areas if area.as_pointer() not in before] + [source]
    area = max(halves, key=lambda area: area.x)
    area.type = "IMAGE_EDITOR"
    space = area.spaces.active
    for part in ("show_region_header", "show_region_toolbar", "show_region_ui", "show_region_tool_header", "show_region_hud", "show_region_asset_shelf", "show_gizmo"):
        try:
            setattr(space, part, False)
        except (AttributeError, TypeError):  # not of this editor, or not to be set
            pass
    return area


def close(window):
    """The view's area of the window's screen goes back to its neighbour."""
    area = find(window.screen)
    if area is not None and len(window.screen.areas) > 1:
        with bpy.context.temp_override(window=window, screen=window.screen, area=area):
            bpy.ops.screen.area_close()


def maximise(window, on):
    """The view's area fills the window, or is one of the screen's areas again."""
    area = find(window.screen)
    if area is not None and window.screen.show_fullscreen != on:
        with bpy.context.temp_override(window=window, screen=window.screen, area=area):
            bpy.ops.screen.screen_full_area()


def now(window):
    """The layout the window shows."""
    if find(window.screen) is None:
        return "blender"
    return "view" if window.screen.show_fullscreen else "split"


def go(window, to):
    """Brings the window to the layout `to` (`next`: the one after this one)."""
    here = now(window)
    if to == "next":
        to = ORDER[(ORDER.index(here) + 1) % len(ORDER)]
    if to not in ORDER or to == here:
        return
    if window.screen.show_fullscreen:
        if find(window.screen) is None:
            return  # another area is maximised: its own business
        maximise(window, False)
    if to == "blender":
        close(window)
    elif find(window.screen) is None:
        make(window)
    window.screen[MARK] = "blender" if find(window.screen) is None else to
    if to == "view":
        maximise(window, True)


def settle(window, start):
    """The view's area as the screen's choice has it; a screen without a choice gets `start`."""
    screen = window.screen
    if screen.show_fullscreen:
        return find(screen)
    area, chosen = find(screen), screen.get(MARK)
    if chosen is None and area is None:
        go(window, start)
        if window.screen is screen and MARK not in screen:
            screen[MARK] = "blender"
    elif area is None and chosen != "blender":
        screen[MARK] = "blender"  # closed by hand
    elif area is not None and chosen in (None, "blender"):
        screen[MARK] = "split"  # came with the file's layout, or made by hand
    return find(window.screen)
