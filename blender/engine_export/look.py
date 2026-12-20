# The game's look in Blender's viewport, so what the artist sees is what the game shows.
#
# The engine draws colours as they are (no film curve) at an exposure of 1, lights a scene by
# its lamps and by a flat ambient light (the scene's SceneLighting component), and a lamp's
# watts here are its lumens there. So, for a file of a game:
#
# * the scene's colour management is Standard, exposure 0 (Blender's default, AgX, is a film
#   curve the game does not have);
# * the world lights with the scene's ambient light, strength 1 - kept in step with the
#   component - and shows the eye a dark backdrop;
# * the 3D views show materials (Material Preview) instead of the grey Solid view, lit by the
#   scene's own lamps and world when it has them, by Blender's studio light when it has none
#   (a prefab) - as the engine's editor does.
#
# The views and the colour management are set once a file, and the views then look at the whole
# scene (`fauri_look` on the scene, saved with it): after that they are the artist's to change.
# A material with a shader of the game's own shows by its look (looks.py). The scene's fog
# (`fog`) and what is done to its finished picture (`picture`) follow their components each
# time, as the ambient light does.

import bpy

from . import compositing, fog, picture, skein

VERSION = 1
MARK = "fauri_look"
LIGHTING = "fauri_scene::data::SceneLighting"


def component(type_path):
    """The values of the scene's component of that type (Skein's group of them), or None when
    no object of the scene carries one."""
    if not skein.enabled():
        return None
    key = skein.hash_over_64(type_path)
    for obj in bpy.context.scene.objects:
        for item in getattr(obj, "skein_two", []):
            if item.selected_type_path == type_path and getattr(item, key, None) is not None:
                return getattr(item, key)
    return None


def ambient():
    """The scene's ambient light as linear (r, g, b), or None when it carries no SceneLighting."""
    value = getattr(component(LIGHTING), "ambient", None)
    return None if value is None else (value.red, value.green, value.blue)


BACKDROP = (0.05, 0.05, 0.055, 1.0)


def world(colour):
    """The scene's world lights with that colour, flat, and is a dark backdrop to the eye (the
    game shows its sky there, which Blender has not)."""
    scene = bpy.context.scene
    if scene.world is None:
        scene.world = bpy.data.worlds.new("World")
    scene.world.use_nodes = True
    tree = scene.world.node_tree
    light = tree.nodes.get("fauri_ambient")
    if light is None:
        # Ours from here on: what the camera sees is the backdrop, everything else the light.
        tree.nodes.clear()
        light = tree.nodes.new("ShaderNodeBackground")
        light.name = "fauri_ambient"
        backdrop = tree.nodes.new("ShaderNodeBackground")
        backdrop.name = "fauri_backdrop"
        backdrop.inputs[0].default_value = BACKDROP
        path = tree.nodes.new("ShaderNodeLightPath")
        mix = tree.nodes.new("ShaderNodeMixShader")
        out = tree.nodes.new("ShaderNodeOutputWorld")
        tree.links.new(path.outputs["Is Camera Ray"], mix.inputs[0])
        tree.links.new(light.outputs[0], mix.inputs[1])
        tree.links.new(backdrop.outputs[0], mix.inputs[2])
        tree.links.new(mix.outputs[0], out.inputs[0])
        for index, node in enumerate((path, light, backdrop, mix, out)):
            node.location = (220 * index - 440, 0 if node is not backdrop else -160)
    wanted = (colour[0], colour[1], colour[2], 1.0)
    if tuple(light.inputs[0].default_value) != wanted:
        light.inputs[0].default_value = wanted
    if light.inputs[1].default_value != 1.0:
        light.inputs[1].default_value = 1.0


def views(lit):
    """The 3D views that still show the grey Solid view show materials."""
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type != "VIEW_3D":
                continue
            shading = area.spaces[0].shading
            if shading.type == "SOLID":
                shading.type = "MATERIAL"
            shading.use_scene_lights = lit
            shading.use_scene_world = lit
            shading.use_scene_lights_render = True
            shading.use_scene_world_render = True


def apply(force=False):
    """Brings the open file to the game's look; the once-a-file parts only when not done yet."""
    scene = bpy.context.scene
    colour = ambient()
    if colour is not None:
        world(colour)
    fog.apply(component(fog.FOG))
    post = component(picture.POST)
    picture.apply(post)
    compositing.settle(scene, bool(scene.get(fog.MARK) or scene.get(picture.MARK)))
    if not force and scene.get(MARK, 0) >= VERSION:
        return
    if post is None:
        settings = scene.view_settings
        settings.view_transform, settings.look, settings.exposure, settings.gamma = "Standard", "None", 0.0, 1.0
    views(colour is not None or any(obj.type == "LIGHT" for obj in scene.objects))
    scene[MARK] = VERSION
    if not bpy.app.background:
        # Once the windows are there: the file's first look is at all of it.
        bpy.app.timers.register(frame, first_interval=0.2)


def frame():
    """Every 3D view of the open windows looks at the whole scene."""
    for window in bpy.context.window_manager.windows:
        for area in window.screen.areas:
            region = next((region for region in area.regions if region.type == "WINDOW"), None)
            if area.type == "VIEW_3D" and region is not None:
                try:
                    with bpy.context.temp_override(window=window, area=area, region=region):
                        bpy.ops.view3d.view_all(center=False)
                except RuntimeError:
                    pass
    return None
