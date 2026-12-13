# Parsed BSN values (bsn.py) back to BSN text, for components kept as text in Blender.


def emit(patch):
    """One component as BSN text, as the converter reads it back."""
    if patch["value"] is None:
        return patch["path"]
    return value(patch["value"])


def value(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, (int, float)):
        return repr(v)
    if isinstance(v, str):
        return '"' + v.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(v, list):
        return "[" + ", ".join(value(item) for item in v) + "]"
    if isinstance(v, dict) and "fields" in v:
        body = ", ".join(f"{key}: {value(item)}" for key, item in v["fields"].items())
        return f"{v['path'] or ''} {{ {body} }}".strip()
    if isinstance(v, dict) and "items" in v:
        return f"{v['path'] or ''}(" + ", ".join(value(item) for item in v["items"]) + ")"
    if isinstance(v, dict) and "path" in v:
        return v["path"]
    if isinstance(v, dict):
        return "map[" + ", ".join(f"({value(key)}, {value(item)})" for key, item in v.items()) + "]"
    raise ValueError(f"cannot write {v!r}")
