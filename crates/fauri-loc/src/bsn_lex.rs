//! The pieces of a `.bsn` file's text the scanner of entities (`bsn_text`) reads: names,
//! component paths, bracketed values, string fields.

use std::ops::Range;

/// `Name` or `"Two words"` after a `#`, and where it ends.
pub(crate) fn name_at(text: &str, at: usize) -> (String, usize) {
    let rest = &text[at..];
    if let Some(quoted) = rest.strip_prefix('"') {
        let close = quoted.find('"').unwrap_or(quoted.len());
        return (quoted[..close].to_owned(), (at + close + 2).min(text.len()));
    }
    let end = rest.find(|c: char| c.is_whitespace() || matches!(c, ',' | '[' | ']' | '{' | '(')).unwrap_or(rest.len());
    (rest[..end].to_owned(), at + end)
}

/// The spaces the line of `at` starts with.
pub(crate) fn indent(text: &str, at: usize) -> String {
    let start = text[..at].rfind('\n').map_or(0, |found| found + 1);
    text[start..at].chars().take_while(|c| *c == ' ' || *c == '\t').collect()
}

/// The last path before a brace: `fauri_ui_core::text::Label3d {` gives `…Label3d`.
pub(crate) fn path_before(text: &str) -> &str {
    let text = text.trim_end();
    let start = text.rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).map_or(0, |at| at + 1);
    &text[start..]
}

/// The bracketed value starting at `at` (to its closing bracket) and the line ends in it.
pub(crate) fn block(text: &str, at: usize) -> (&str, usize) {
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

/// `name: "value"` inside a component's value: the value, and its literal's place in `body`.
pub(crate) fn field(body: &str, name: &str) -> Option<(String, Range<usize>)> {
    let mut from = 0;
    while let Some(found) = body[from..].find(name) {
        let at = from + found;
        let before_ok = !body[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        let after = &body[at + name.len()..];
        let trimmed = after.trim_start();
        if before_ok && let Some(value) = trimmed.strip_prefix(':') {
            let value_trimmed = value.trim_start();
            let start = body.len() - value_trimmed.len();
            let value = value_trimmed.strip_prefix('"')?;
            let mut out = String::new();
            let mut chars = value.char_indices();
            while let Some((offset, c)) = chars.next() {
                match c {
                    '"' => return Some((out, start..start + offset + 2)),
                    '\\' => out.extend(chars.next().map(|(_, c)| if c == 'n' { '\n' } else { c })),
                    c => out.push(c),
                }
            }
            return None;
        }
        from = at + name.len();
    }
    None
}

/// Skips a string literal after its opening quote; the line ends inside it.
pub(crate) fn skip_string(chars: &mut std::iter::Peekable<std::str::CharIndices>) -> usize {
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
