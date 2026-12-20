# A label's text key in Blender: an object with a `Label3d` (a Skein component, or kept as text
# in `bsn:fauri_ui_core::text::Label3d`) or a text object gets the field "Key" in the Engine
# panel, with a search over the keys of the game's tables (ftl.py). The key is kept where the
# export reads components: in the object's Skein `Localized` when it has one, else as text in
# its custom property `bsn:fauri_locale_core::localized::Localized` - so the export writes
# `Localized { key: "…" }` next to the label, and import_bsn.py brings it back the same way.
#
# A text object with a key shows the source language's text (when the table spells it on one
# line); the panel shows the text, or the key when it is not that simple. The engine's editor
# sets a key through the session (`key`, link.py), as the field does.

import bpy

from . import ftl, save, skein

LABEL = "fauri_ui_core::text::Label3d"
LOCALIZED = "fauri_locale_core::localized::Localized"
KEPT = "bsn:" + LOCALIZED


def _component(obj, path):
    """The object's Skein component of `path` (its values), or None."""
    if not skein.enabled():
        return None
    for item in getattr(obj, "skein_two", []):
        if getattr(item, "selected_type_path", None) == path:
            return getattr(item, skein.hash_over_64(path), None)
    return None


def is_label(obj):
    return obj is not None and (obj.type == "FONT" or _component(obj, LABEL) is not None or isinstance(obj.get("bsn:" + LABEL), str))


def get_key(obj):
    """The object's key: a text (empty: the game's code sets it), or None without `Localized`."""
    found = _component(obj, LOCALIZED)
    if found is not None:
        return getattr(found, "key", "")
    # Kept as text: a bare `Localized` (no key) is an empty key.
    return (ftl.key_of(obj.get(KEPT)) or "") if isinstance(obj.get(KEPT), str) else None


def set_key(obj, key):
    found = _component(obj, LOCALIZED)
    if found is not None:
        found.key = key
    else:
        obj[KEPT] = f"{LOCALIZED} {{ key: {ftl.quote(key)} }}"
    preview(obj, key)


def clear_key(obj):
    if KEPT in obj:
        del obj[KEPT]


def game_keys():
    here = save.place()
    if here is None or isinstance(here, str):
        return {}
    return ftl.keys(here.assets)


def preview(obj, key):
    """A text object shows the key's text in the source language, when it is plain."""
    text = game_keys().get(key, (None, None))[1]
    if obj.type == "FONT" and text:
        obj.data.body = text


def _get(self):
    return get_key(self) or ""


def _set(self, value):
    set_key(self, value.strip())


def _search(_self, _context, typed):
    found = game_keys()
    return [(key, f"{found[key][0]}: {found[key][1] or '…'}") for key in ftl.search(found, typed)]


class ENGINE_OT_clear_key(bpy.types.Operator):
    """Take the text key off this label: it shows its own text again"""
    bl_idname = "object.engine_clear_key"
    bl_label = "No Key"

    def execute(self, context):
        if context.object is not None:
            clear_key(context.object)
        return {"FINISHED"}


def draw(layout, context):
    """The selected label's key and its text, in the Engine panel."""
    obj = context.object
    if not is_label(obj):
        return
    box = layout.box()
    box.label(text="Text", icon="FONT_DATA")
    if _component(obj, LOCALIZED) is not None and isinstance(obj.get(KEPT), str):
        box.label(text="Localized twice (Skein and bsn:): remove one", icon="ERROR")
    row = box.row(align=True)
    row.prop(obj, "fauri_text_key", text="Key")
    if isinstance(obj.get(KEPT), str):
        row.operator(ENGINE_OT_clear_key.bl_idname, text="", icon="X")
    key = get_key(obj)
    found = game_keys()
    if not found:
        box.label(text="The game has no texts (assets/locales/locales.ron)", icon="INFO")
    elif key is None:
        box.label(text="No key: the label keeps its own text", icon="INFO")
    elif key == "":
        box.label(text="Empty key: the game's code sets the text", icon="INFO")
    elif key not in found:
        box.label(text=f"No key {key} in the tables", icon="ERROR")
    else:
        table, text = found[key]
        box.label(text=text if text is not None else f"{key} (not plain text: see {table}.ftl)")
    if obj.type == "FONT" and _component(obj, LABEL) is None and not isinstance(obj.get("bsn:" + LABEL), str):
        box.label(text="No Label3d: the game draws no label for it", icon="INFO")


classes = (ENGINE_OT_clear_key,)


def register():
    bpy.types.Object.fauri_text_key = bpy.props.StringProperty(  # type: ignore
        name="Key",
        description="The label's text key in the game's tables (Localized); empty: the game's code sets the text",
        get=_get,
        set=_set,
        search=_search,
        search_options={"SUGGESTION"},
    )


def unregister():
    if hasattr(bpy.types.Object, "fauri_text_key"):
        del bpy.types.Object.fauri_text_key
