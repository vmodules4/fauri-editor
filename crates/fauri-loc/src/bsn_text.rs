//! A `.bsn` file's entities as text, for the checks and for changing one entity's key in place:
//! entities are the items of `[ … ]` lists (and the file itself), separated by commas; their
//! components are the paths at that level; `#Name` (or `#"Two words"`) names one.
//!
//! A label meant to keep its own text is marked with a comment (see [`RAW`]): `// loc-raw`
//! among an entity's components marks that entity; `// loc-raw: Menu/Title` anywhere marks the
//! entity at that path of names; `// loc-raw: *` marks the whole file.

use std::ops::Range;

use crate::bsn_lex::{block, field, indent, name_at, path_before, skip_string};

/// The marker of labels that keep their own text on purpose.
pub const RAW: &str = "loc-raw";

/// One entity as the file spells it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntityText {
    /// Its names from below the file's root down to it (`""` for an entity without a name);
    /// the root's is empty.
    pub path: Vec<String>,
    pub key: Option<KeyText>,
    pub label: Option<LabelText>,
    /// Marked `// loc-raw` among its components.
    pub raw: bool,
}

impl EntityText {
    /// The path as findings and markers spell it: `Main Page/Play`; the root is `(root)`.
    pub fn shown(&self) -> String {
        if self.path.is_empty() { "(root)".to_owned() } else { self.path.iter().map(|name| if name.is_empty() { "(unnamed)" } else { name }).collect::<Vec<_>>().join("/") }
    }
}

/// A `Localized { key: "…" }`, or a bare `Localized` (an empty key).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyText {
    pub key: String,
    pub line: usize,
    /// The key's string literal, quotes included (none: the component has no `key`).
    pub literal: Option<Range<usize>>,
    /// The whole component, from its path to its end.
    pub whole: Range<usize>,
    /// The spaces its line starts with.
    pub indent: String,
}

/// A `Label3d { … }` (or a bare `Label3d`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelText {
    pub line: usize,
    pub text: String,
    pub font: String,
    /// Just after the component.
    pub end: usize,
    /// The spaces its line starts with.
    pub indent: String,
}

/// A whole file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileText {
    pub entities: Vec<EntityText>,
    /// `// loc-raw: *`.
    pub raw: bool,
    /// `// loc-raw: <path>` lines.
    pub raw_paths: Vec<String>,
}

impl FileText {
    /// Whether the entity's label keeps its own text on purpose.
    pub fn is_raw(&self, entity: &EntityText) -> bool {
        self.raw || entity.raw || self.raw_paths.contains(&entity.shown())
    }
}

/// Reads the entities of a `.bsn` text.
pub fn entities(text: &str) -> FileText {
    let mut file = FileText::default();
    let mut stack: Vec<EntityText> = vec![EntityText::default()];
    let mut chars = text.char_indices().peekable();
    let mut line = 1;
    let new_child = |stack: &[EntityText]| {
        let mut path = stack.last().map(|parent| parent.path.clone()).unwrap_or_default();
        path.push(String::new());
        EntityText { path, ..EntityText::default() }
    };
    while let Some((at, c)) = chars.next() {
        match c {
            '\n' => line += 1,
            '"' => line += skip_string(&mut chars),
            '/' if text[at..].starts_with("//") => {
                let end = text[at..].find('\n').map_or(text.len(), |end| at + end);
                marker(&text[at + 2..end], stack.last_mut().expect("never empty"), &mut file);
                while chars.peek().is_some_and(|(next, _)| *next < end) {
                    chars.next();
                }
            }
            '#' => {
                let (name, end) = name_at(text, at + 1);
                if let Some(last) = stack.last_mut().and_then(|entity| entity.path.last_mut()) {
                    *last = name;
                }
                while chars.peek().is_some_and(|(next, _)| *next < end) {
                    chars.next();
                }
            }
            '[' => {
                let child = new_child(&stack);
                stack.push(child);
            }
            ']' | ',' => {
                if stack.len() > 1 {
                    file.entities.push(stack.pop().expect("checked"));
                }
                if c == ',' {
                    let child = new_child(&stack);
                    stack.push(child);
                }
            }
            '{' | '(' => {
                // A component's value: read whole, then looked into.
                let (body, lines) = block(text, at);
                let path = path_before(&text[..at]);
                let entity = stack.last_mut().expect("never empty");
                if path.ends_with("Localized") {
                    let found = field(body, "key");
                    let start = text[..at].trim_end().len() - path.len();
                    let key = found.as_ref().map(|(key, _)| key.clone()).unwrap_or_default();
                    entity.key = Some(KeyText { key, line, literal: found.map(|(_, span)| at + span.start..at + span.end), whole: start..at + body.len(), indent: indent(text, at) });
                } else if path.ends_with("Label3d") {
                    let text_of = |name| field(body, name).map(|(value, _)| value).unwrap_or_default();
                    entity.label = Some(LabelText { line, text: text_of("text"), font: text_of("font"), end: at + body.len(), indent: indent(text, at) });
                }
                line += lines;
                let end = at + body.len();
                while chars.peek().is_some_and(|(next, _)| *next < end) {
                    chars.next();
                }
            }
            c if c.is_alphabetic() || c == '_' => {
                // A path; a bare `Label3d` (no value) is a label with its defaults, a bare
                // `Localized` an empty key.
                let end = text[at..].find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).map_or(text.len(), |end| at + end);
                let next = text[end..].trim_start_matches([' ', '\t']).chars().next();
                let bare = !matches!(next, Some('{' | '('));
                let entity = stack.last_mut().expect("never empty");
                if bare && text[at..end].ends_with("Label3d") {
                    entity.label = Some(LabelText { line, text: String::new(), font: String::new(), end, indent: indent(text, at) });
                } else if bare && text[at..end].ends_with("Localized") {
                    entity.key = Some(KeyText { key: String::new(), line, literal: None, whole: at..end, indent: indent(text, at) });
                }
                while chars.peek().is_some_and(|(next, _)| *next < end) {
                    chars.next();
                }
            }
            _ => {}
        }
    }
    // The root, and what an unclosed list left open.
    file.entities.extend(stack.into_iter().rev());
    file
}

/// A comment: the raw marker, for the entity it is in, a path, or the file.
fn marker(comment: &str, entity: &mut EntityText, file: &mut FileText) {
    let Some(rest) = comment.trim().strip_prefix(RAW) else { return };
    match rest.trim().strip_prefix(':').map(str::trim) {
        None | Some("") => entity.raw = true,
        Some("*") => file.raw = true,
        Some(path) => file.raw_paths.push(path.to_owned()),
    }
}
