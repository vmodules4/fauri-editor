# Bevy transforms (Y up, parsed BSN) as Blender object transforms (Z up).

def place(obj, value, light=False):
    """A Bevy transform (Y up) as the object's local transform (Z up), the way Blender's glTF
    importer turns nodes: (x, y, z) -> (x, -z, y). A light shines down its -Z in Bevy and in
    Blender alike, so it gets the turn the importer gives lights (+90 degrees about X)."""
    fields = (value or {}).get("fields", {})
    t = vec(fields.get("translation"), "xyz", 0.0)
    r = vec(fields.get("rotation"), "xyzw", None) or [0.0, 0.0, 0.0, 1.0]
    s = vec(fields.get("scale"), "xyz", 1.0)
    obj.location = (t[0], -t[2], t[1])
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = (r[3], r[0], -r[2], r[1])
    obj.scale = (s[0], s[2], s[1])
    if light:
        from mathutils import Quaternion
        obj.rotation_quaternion = obj.rotation_quaternion @ Quaternion((1.0, 0.0, 0.0), 1.5707963267948966)


def vec(value, axes, default):
    if value is None:
        return [default] * len(axes) if default is not None else None
    fields = value["fields"]
    return [float(fields.get(axis, 1.0 if axis == "w" else 0.0)) for axis in axes]
