//! Keys scenes use: `Localized { key: "…" }` on an entity of a `.bsn` file, and labels with
//! a text of their own and no key (`Label3d { text: "PLAY" }` without `Localized`), which no
//! language changes. A label's `font` tells the role its key's letters are drawn with.

use crate::code::Use;

/// A label with a text and no `Localized` (file, line, text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unkeyed {
    pub file: String,
    pub line: usize,
    pub text: String,
}

/// What one scene file says about texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scene {
    pub uses: Vec<Use>,
    pub unkeyed: Vec<Unkeyed>,
    /// Key -> font role of the label it is on, when the label names one.
    pub roles: Vec<(String, String)>,
}

/// One entity's components as far as texts go.
#[derive(Default)]
struct Entity {
    key: Option<(String, usize)>,
    label: Option<(usize, String, String)>,
}

/// Reads a `.bsn` file: entities are the items of `[ … ]` lists (and the file itself),
/// separated by commas; their components are the paths at that level.
pub fn scan(file: &str, text: &str) -> Scene {
    let mut scene = Scene::default();
    let mut stack: Vec<Entity> = vec![Entity::default()];
    let mut chars = text.char_indices().peekable();
    let mut line = 1;
    while let Some((at, c)) = chars.next() {
        match c {
            '\n' => line += 1,
            '"' => line += skip_string(&mut chars),
            '/' if text[at..].starts_with("//") => {
                while chars.peek().is_some_and(|(_, c)| *c != '\n') {
                    chars.next();
                }
            }
            '[' => stack.push(Entity::default()),
            ']' => {
                let done = stack.pop().unwrap_or_default();
                finish(file, done, &mut scene);
                if stack.is_empty() {
                    stack.push(Entity::default());
                }
            }
            ',' => {
                let done = stack.pop().unwrap_or_default();
                finish(file, done, &mut scene);
                stack.push(Entity::default());
            }
            '{' | '(' => {
                // A component's value: read whole, then looked into.
                let (body, lines) = block(text, at);
                let path = path_before(&text[..at]);
                let entity = stack.last_mut().expect("never empty");
                if path.ends_with("Localized") {
                    if let Some(key) = field(body, "key") {
                        entity.key = Some((key, line));
                    }
                } else if path.ends_with("Label3d") {
                    let text = field(body, "text").unwrap_or_default();
                    entity.label = Some((line, text, field(body, "font").unwrap_or_default()));
                }
                line += lines;
                let end = at + body.len();
                while chars.peek().is_some_and(|(next, _)| *next < end) {
                    chars.next();
                }
            }
            _ => {}
        }
    }
    while let Some(done) = stack.pop() {
        finish(file, done, &mut scene);
    }
    scene
}

fn finish(file: &str, entity: Entity, scene: &mut Scene) {
    match (entity.key, entity.label) {
        // An empty key: a label the game's code fills (`Localized::default()`); no key is used.
        (Some((key, _)), _) if key.is_empty() => {}
        (Some((key, line)), label) => {
            if let Some((_, _, role)) = label.filter(|(_, _, role)| !role.is_empty()) {
                scene.roles.push((key.clone(), role));
            }
            scene.uses.push(Use { key, values: Vec::new(), file: file.to_owned(), line });
        }
        (None, Some((line, text, _))) if text.chars().any(char::is_alphabetic) => scene.unkeyed.push(Unkeyed { file: file.to_owned(), line, text }),
        _ => {}
    }
}

/// The last path before a brace: `fauri_ui_core::text::Label3d {` gives `…Label3d`.
fn path_before(text: &str) -> &str {
    let text = text.trim_end();
    let start = text.rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).map_or(0, |at| at + 1);
    &text[start..]
}

/// The bracketed value starting at `at` (to its closing bracket) and the line ends in it.
fn block(text: &str, at: usize) -> (&str, usize) {
    let (mut depth, mut in_string, mut previous) = (0i32, false, ' ');
    for (offset, c) in text[at..].char_indices() {
        match c {
            '"' if previous != '\\' => in_string = !in_string,
            _ if in_string => {}
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => {
                depth -= 1;
                if depth == 0 {
                    let body = &text[at..at + offset + 1];
                    return (body, body.matches('\n').count());
                }
            }
            _ => {}
        }
        previous = if previous == '\\' && c == '\\' { ' ' } else { c };
    }
    (&text[at..], text[at..].matches('\n').count())
}

/// `name: "value"` inside a component's value.
fn field(body: &str, name: &str) -> Option<String> {
    let mut rest = body;
    while let Some(at) = rest.find(name) {
        let before_ok = !rest[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        let after = rest[at + name.len()..].trim_start();
        if before_ok && let Some(value) = after.strip_prefix(':') {
            let value = value.trim_start().strip_prefix('"')?;
            let mut out = String::new();
            let mut chars = value.chars();
            while let Some(c) = chars.next() {
                match c {
                    '"' => return Some(out),
                    '\\' => out.extend(chars.next().map(|c| if c == 'n' { '\n' } else { c })),
                    c => out.push(c),
                }
            }
            return None;
        }
        rest = &rest[at + name.len()..];
    }
    None
}

/// Skips a string literal after its opening quote; the line ends inside it.
fn skip_string(chars: &mut std::iter::Peekable<std::str::CharIndices>) -> usize {
    let mut lines = 0;
    while let Some((_, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => break,
            '\n' => lines += 1,
            _ => {}
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_empty_key_marks_a_label_the_code_fills() {
        let text = "[\n    fauri_ui_core::text::Label3d { size: 0.1 }\n    fauri_locale_core::localized::Localized { key: \"\" }\n    ,\n    fauri_ui_core::text::Label3d { text: \"PLAY\" }\n]\n";
        let scene = super::scan("a.bsn", text);
        assert!(scene.uses.is_empty(), "no key is used: {:?}", scene.uses);
        assert_eq!(scene.unkeyed.len(), 1, "a label with its own text is still reported");
    }
}
