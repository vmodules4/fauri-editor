# The 3D view's camera, to and from the engine's axes (Y up; Blender's are Z up): what the
# link says of this view and what it takes from the editor's.

import math

import bpy
from mathutils import Quaternion, Vector

# Blender's axes -> the engine's: a quarter turn about X.
TO_ENGINE = Quaternion((1.0, 0.0, 0.0), -math.pi / 2.0)
TO_BLENDER = TO_ENGINE.inverted()


def space():
    """The first 3D view of the open windows: its area and its view data, or None."""
    for window in bpy.context.window_manager.windows:
        for area in window.screen.areas:
            if area.type == "VIEW_3D" and area.spaces.active.region_3d:
                return area, area.spaces.active.region_3d
    return None


def view():
    """The first 3D view's place and direction in the engine's axes, or None."""
    found = space()
    if found is None:
        return None
    eye = found[1].view_matrix.inverted()
    position, rotation = TO_ENGINE @ eye.to_translation(), TO_ENGINE @ eye.to_quaternion()
    return [round(n, 4) for n in position], [round(n, 5) for n in (rotation.x, rotation.y, rotation.z, rotation.w)]


def lens(angle):
    """The first 3D view gets the focal length that shows what the editor's camera shows
    (`angle`: its vertical angle, radians). Blender's view measures its lens over the longer
    side of the area, at twice a camera's sensor."""
    found = space()
    if found is None or not angle or not 0.05 < angle < 3.0:
        return
    area = found[0]
    region = next((region for region in area.regions if region.type == "WINDOW"), None)
    if region is None or region.width < 8 or region.height < 8:
        return
    wanted = 36.0 / math.tan(angle / 2.0) * (region.height / region.width if region.width >= region.height else 1.0)
    wanted = min(max(wanted, 1.0), 250.0)
    if abs(area.spaces.active.lens - wanted) > 0.05:
        area.spaces.active.lens = wanted


def look(position, rotation):
    """The first 3D view looks from that place in that direction (the engine's axes, the
    rotation as x, y, z, w): a perspective view, as the editor's is, at its own distance."""
    found = space()
    if found is None or len(position) != 3 or len(rotation) != 4:
        return
    area, region = found
    turned = (TO_BLENDER @ Quaternion((rotation[3], rotation[0], rotation[1], rotation[2]))).normalized()
    if region.view_perspective != "PERSP":
        region.view_perspective = "PERSP"
    region.view_rotation = turned
    # The view turns about a point `view_distance` in front of the eye.
    region.view_location = TO_BLENDER @ Vector(position) - turned @ Vector((0.0, 0.0, region.view_distance))
    region.update()
    area.tag_redraw()
