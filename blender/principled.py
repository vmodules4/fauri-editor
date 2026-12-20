# A StandardMaterial file's fields (parsed BSN, bsn.py) as a Principled BSDF material, built the
# way Blender's glTF export reads it back: base colour (texture x colour through a Multiply
# node: a texture linked straight drops the colour), metallic, roughness, alpha
# (Blend: the texture's alpha; Mask: `1 - (alpha < cutoff)`), emission (texture x colour through
# a Multiply node, the brightest channel as the strength), the normal map (a Non-Color image
# through a Normal Map node), double sided.

import os

import bpy

CARRIED = ("base_color", "base_color_texture", "perceptual_roughness", "metallic", "emissive", "emissive_texture", "normal_map_texture", "double_sided", "alpha_mode", "cull_mode")


def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def color(value, default):
    """A `bevy_color::color::Color` (or a LinearRgba struct) as linear RGBA."""
    if value is None:
        return default
    if "fields" in value:
        return [float(value["fields"].get(k, 1.0 if k == "alpha" else 0.0)) for k in ("red", "green", "blue", "alpha")]
    inner = value["items"][0]["fields"]
    rgba = [float(inner.get(k, 1.0)) for k in ("red", "green", "blue", "alpha")]
    if value["path"].endswith("::Srgba"):
        rgba = [srgb_to_linear(c) for c in rgba[:3]] + [rgba[3]]
    return rgba


def build(material, fields, assets, report):
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    bsdf = nodes["Principled BSDF"]

    def image(path):
        node = nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(os.path.join(assets, path), check_existing=True)
        return node

    def math(operation, a, b):
        node = nodes.new("ShaderNodeMath")
        node.operation = operation
        for index, value in enumerate((a, b)):
            if isinstance(value, (int, float)):
                node.inputs[index].default_value = value
            else:
                links.new(value, node.inputs[index])
        return node.outputs[0]

    def multiply(socket, rgba):
        mix = nodes.new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.inputs[0].default_value = 1.0
        links.new(socket, mix.inputs[6])
        mix.inputs[7].default_value = list(rgba[:3]) + [1.0]
        return mix.outputs[2]

    base = color(fields.get("base_color"), [1.0, 1.0, 1.0, 1.0])
    bsdf.inputs["Base Color"].default_value = base
    bsdf.inputs["Alpha"].default_value = base[3]
    bsdf.inputs["Roughness"].default_value = float(fields.get("perceptual_roughness", 0.5))
    bsdf.inputs["Metallic"].default_value = float(fields.get("metallic", 0.0))
    texture = image(fields["base_color_texture"]) if fields.get("base_color_texture") else None
    if texture:
        links.new(multiply(texture.outputs["Color"], base) if base[:3] != [1.0, 1.0, 1.0] else texture.outputs["Color"], bsdf.inputs["Base Color"])

    alpha = (fields.get("alpha_mode") or {"path": "Opaque"})
    mode = alpha["path"].rsplit("::", 1)[-1]
    if mode == "Blend" and texture:
        links.new(texture.outputs["Alpha"], bsdf.inputs["Alpha"])
    if mode == "Blend":
        material.surface_render_method = "BLENDED"
    elif mode == "Mask":
        cutoff = float(alpha["items"][0]) if alpha.get("items") else 0.5
        source = texture.outputs["Alpha"] if texture else base[3]
        links.new(math("SUBTRACT", 1.0, math("LESS_THAN", source, cutoff)), bsdf.inputs["Alpha"])
    elif mode != "Opaque":
        report.append(f"{material.name}: alpha mode {mode} not carried into Blender")

    emissive = color(fields.get("emissive"), [0.0, 0.0, 0.0, 1.0])[:3]
    strength = max(emissive)
    if strength > 0.0:
        tint = [c / strength for c in emissive] + [1.0]
        bsdf.inputs["Emission Strength"].default_value = strength
        bsdf.inputs["Emission Color"].default_value = tint
        if fields.get("emissive_texture"):
            links.new(multiply(image(fields["emissive_texture"]).outputs["Color"], tint), bsdf.inputs["Emission Color"])
    if fields.get("normal_map_texture"):
        picture = image(fields["normal_map_texture"])
        # Directions, not colours: read as they are.
        picture.image.colorspace_settings.name = "Non-Color"
        bump = nodes.new("ShaderNodeNormalMap")
        links.new(picture.outputs["Color"], bump.inputs["Color"])
        links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    material.use_backface_culling = not fields.get("double_sided", False)
    for key in fields:
        if key not in CARRIED:
            report.append(f"{material.name}: {key} not carried into Blender")
