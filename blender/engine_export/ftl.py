# The game's text keys as the add-on needs them, without Fluent: the source language and the
# tables of `<assets>/locales/locales.ron`, and the keys of the source language's `.ftl` files.
# A message written on one line with no `{ }` (`menu-play = Play`) gives its text; any other
# (values, choices, more lines) gives None, and the panel shows the key instead. No `bpy`:
# tests/test_texts.py runs it with plain Python.

import os
import re

_KEY = re.compile(r"^([A-Za-z][A-Za-z0-9_-]*)[ \t]*=[ \t]*(.*)$")
_ATTRIBUTE = re.compile(r"^[ \t]+\.([A-Za-z][A-Za-z0-9_-]*)[ \t]*=[ \t]*(.*)$")
# Path of the table files -> (their change times, what they gave).
_cache = {}


def strip_comments(text):
    """RON text without `//` comments (a `//` inside a string, such as a link, stays)."""
    out, quoted, at = [], False, 0
    while at < len(text):
        c = text[at]
        if c == '"' and (at == 0 or text[at - 1] != "\\"):
            quoted = not quoted
        if not quoted and text.startswith("//", at):
            end = text.find("\n", at)
            at = len(text) if end < 0 else end
            continue
        out.append(c)
        at += 1
    return "".join(out)


def manifest(assets):
    """(source language, tables) of the game's locales.ron, or None without one."""
    try:
        with open(os.path.join(assets, "locales", "locales.ron"), encoding="utf-8") as file:
            text = strip_comments(file.read())
    except OSError:
        return None
    source = re.search(r"\bsource\s*:\s*\"([^\"]*)\"", text)
    tables = re.search(r"\btables\s*:\s*\[([^\]]*)\]", text)
    if source is None:
        return None
    return source.group(1), re.findall(r"\"([^\"]*)\"", tables.group(1)) if tables else []


def read(text):
    """key -> text (None when not plain) of one table; attributes as `key.name`."""
    out = {}
    lines = text.replace("\r\n", "\n").split("\n")
    message = None
    for at, line in enumerate(lines):
        more = at + 1 < len(lines) and lines[at + 1][:1] in (" ", "\t") and lines[at + 1].strip() and not lines[at + 1].strip().startswith(".")
        found = _KEY.match(line)
        if found:
            message = found.group(1)
            out[message] = plain(found.group(2), more)
            continue
        found = _ATTRIBUTE.match(line)
        if found and message:
            out[f"{message}.{found.group(1)}"] = plain(found.group(2), more)
        elif line[:1] not in (" ", "\t", ""):
            message = None  # a comment or a term: what follows is not this message's
    return out


def plain(value, more):
    value = value.strip()
    return value if value and not more and "{" not in value and "}" not in value else None


def keys(assets):
    """key -> (table, text or None) of the source language; {} for a game without texts."""
    found = manifest(assets)
    if found is None:
        return {}
    source, tables = found
    files = [(table, os.path.join(assets, "locales", source, table + ".ftl")) for table in tables]
    stamp = tuple(os.path.getmtime(path) if os.path.isfile(path) else 0.0 for _, path in files)
    cached = _cache.get(assets)
    if cached and cached[0] == stamp:
        return cached[1]
    out = {}
    for table, path in files:
        try:
            with open(path, encoding="utf-8") as file:
                for key, text in read(file.read()).items():
                    out.setdefault(key, (table, text))
        except OSError:
            continue
    _cache[assets] = (stamp, out)
    return out


def search(found, typed, limit=200):
    """The keys whose key, table or text has every word typed (any case), the key first."""
    words = typed.lower().split()
    hits = [key for key, (table, text) in found.items() if all(word in f"{key} {table} {text or ''}".lower() for word in words)]
    query = typed.strip().lower()
    hits.sort(key=lambda key: (0 if key == query else 1 if key.startswith(query) else 2, key))
    return hits[:limit]


def quote(text):
    """A string literal as a .bsn file spells it."""
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def key_of(component):
    """The key of a `Localized { key: "…" }` written as text; None when it has none."""
    found = re.search(r"\bkey\s*:\s*\"((?:[^\"\\]|\\.)*)\"", component or "")
    if found is None:
        return None
    return re.sub(r"\\(.)", lambda m: "\n" if m.group(1) == "n" else m.group(1), found.group(1))
