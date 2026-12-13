# Reading Jackdaw scene files (.bsn) as the engine's writer emits them, without Blender: a
# tokenizer and a parser into plain Python values. Used by import_bsn.py.
#
#   Node:   {"name": str | None, "patches": [Patch], "children": [Node]}
#   Patch:  {"path": "a::B", "value": Value | None}   (None: a bare path - marker or unit variant)
#   Value:  float | int | bool | str | list | {"path": str | None, "fields": {...}}   (struct)
#           | {"path": str | None, "items": [...]}                                   (tuple struct)
#           | {"path": "a::E::Variant"}                                             (unit / path)

import re

TOKEN = re.compile(r"""
    (?P<space>\s+|//[^\n]*)
  | (?P<string>"(?:[^"\\]|\\.)*")
  | (?P<number>-?\d+(?:\.\d+)?(?:[eE][-+]?\d+)?)
  | (?P<path>[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*|<[^<>]*(?:<[^<>]*>[^<>]*)*>)*)
  | (?P<punct>[#{}()\[\],:])
""", re.VERBOSE)


def tokens(text):
    out, at = [], 0
    while at < len(text):
        match = TOKEN.match(text, at)
        if not match:
            raise ValueError(f"cannot read {text[at:at + 30]!r}")
        at = match.end()
        kind = match.lastgroup
        if kind != "space":
            out.append((kind, match.group(kind)))
    return out


class Parser:
    def __init__(self, text):
        self.items = tokens(text)
        self.at = 0

    def peek(self, offset=0):
        index = self.at + offset
        return self.items[index] if index < len(self.items) else (None, None)

    def take(self, expected=None):
        token = self.peek()
        if expected is not None and token[1] != expected:
            raise ValueError(f"expected {expected!r}, got {token[1]!r}")
        self.at += 1
        return token

    def nodes(self, closing=None):
        """Nodes up to `closing` (or the end), separated by commas."""
        out = []
        while self.peek()[1] not in (closing, None):
            out.append(self.node(closing))
            if self.peek()[1] == ",":
                self.take()
        return out

    def node(self, closing):
        node = {"name": None, "patches": [], "children": []}
        if self.peek()[1] == "#":
            self.take()
            kind, name = self.take()
            node["name"] = name[1:-1] if kind == "string" else name
        while self.peek()[1] not in (",", closing, None):
            kind, path = self.take()
            if kind != "path":
                raise ValueError(f"expected a component, got {path!r}")
            if path == "bevy_ecs::hierarchy::Children":
                self.take("[")
                node["children"] = self.nodes("]")
                self.take("]")
            else:
                node["patches"].append({"path": path, "value": self.after_path(path)})
        return node

    def after_path(self, path):
        nxt = self.peek()[1]
        if nxt == "{":
            return {"path": path, "fields": self.fields()}
        if nxt == "(":
            return {"path": path, "items": self.items_of("(", ")")}
        return None

    def fields(self):
        self.take("{")
        out = {}
        while self.peek()[1] != "}":
            _, key = self.take()
            self.take(":")
            out[key] = self.value()
            if self.peek()[1] == ",":
                self.take()
        self.take("}")
        return out

    def items_of(self, opening, closing):
        self.take(opening)
        out = []
        while self.peek()[1] != closing:
            out.append(self.value())
            if self.peek()[1] == ",":
                self.take()
        self.take(closing)
        return out

    def value(self):
        kind, text = self.peek()
        if kind == "string":
            self.take()
            return bytes(text[1:-1], "utf-8").decode("unicode_escape")
        if kind == "number":
            self.take()
            return float(text) if any(c in text for c in ".eE") else int(text)
        if text == "[":
            return self.items_of("[", "]")
        if text == "{":
            return {"path": None, "fields": self.fields()}
        if text == "(":
            return {"path": None, "items": self.items_of("(", ")")}
        if kind == "path":
            self.take()
            if text in ("true", "false"):
                return text == "true"
            if text == "map" and self.peek()[1] == "[":
                return {pair["items"][0]: pair["items"][1] for pair in self.items_of("[", "]")}
            value = self.after_path(text)
            return value if value is not None else {"path": text}
        raise ValueError(f"unexpected {text!r}")


def parse(text):
    """The root nodes of a scene or prefab file. A scene file lists its roots in a top-level
    `Children [...]` with no name of its own: those are the roots."""
    nodes = Parser(text).nodes()
    if len(nodes) == 1 and nodes[0]["name"] is None and not nodes[0]["patches"]:
        return nodes[0]["children"]
    return nodes


def material(text):
    """A material file: (type path, fields) of its one asset."""
    lines = [line for line in text.splitlines() if not line.startswith("// jackdaw asset")]
    nodes = parse("\n".join(lines))
    patch = nodes[0]["patches"][0]
    return patch["path"], patch["value"]["fields"] if patch["value"] else {}
