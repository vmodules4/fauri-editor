//! The tokens of a RON text with their places, and the structure found in them: a struct's
//! fields, a list's items. Enough to change `locales.ron` in place.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Token<'a> {
    Str(&'a str),
    Word(&'a str),
    Punct(char),
}

/// Tokens with their byte ranges; comments and spaces skipped.
pub(crate) fn tokens(text: &str) -> Vec<(Token<'_>, usize, usize)> {
    let (bytes, mut out, mut at) = (text.as_bytes(), Vec::new(), 0);
    while at < bytes.len() {
        let c = bytes[at];
        if text[at..].starts_with("//") {
            at += text[at..].find('\n').unwrap_or(text.len() - at);
        } else if text[at..].starts_with("/*") {
            at += text[at..].find("*/").map_or(text.len() - at, |end| end + 2);
        } else if c == b'"' {
            let mut end = at + 1;
            while end < bytes.len() && bytes[end] != b'"' {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            out.push((Token::Str(&text[at + 1..end.min(text.len())]), at, (end + 1).min(text.len())));
            at = end + 1;
        } else if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-' {
            let end = at + text[at..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')).unwrap_or(text.len() - at);
            out.push((Token::Word(&text[at..end]), at, end));
            at = end;
        } else if c.is_ascii_whitespace() {
            at += 1;
        } else {
            let c = text[at..].chars().next().unwrap_or(' ');
            out.push((Token::Punct(c), at, at + c.len_utf8()));
            at += c.len_utf8();
        }
    }
    out
}

/// The index of the token closing the bracket at `open`.
pub(crate) fn closing(tokens: &[(Token, usize, usize)], open: usize) -> usize {
    let mut depth = 0;
    for (index, (token, ..)) in tokens.iter().enumerate().skip(open) {
        match token {
            Token::Punct('(' | '[' | '{') => depth += 1,
            Token::Punct(')' | ']' | '}') => {
                depth -= 1;
                if depth == 0 {
                    return index;
                }
            }
            _ => {}
        }
    }
    tokens.len().saturating_sub(1)
}

/// The token after `name:` among the fields of the struct opened at `open`.
pub(crate) fn field(tokens: &[(Token, usize, usize)], open: usize, name: &str) -> Option<usize> {
    let close = closing(tokens, open);
    let mut index = open + 1;
    while index < close {
        if tokens[index].0 == Token::Word(name) && tokens.get(index + 1).is_some_and(|(token, ..)| *token == Token::Punct(':')) {
            return Some(index + 2);
        }
        index = match tokens[index].0 {
            Token::Punct('(' | '[' | '{') => closing(tokens, index) + 1,
            _ => index + 1,
        };
    }
    None
}

/// The outer struct's `(`.
pub(crate) fn outer(tokens: &[(Token, usize, usize)]) -> Option<usize> {
    tokens.iter().position(|(token, ..)| *token == Token::Punct('('))
}

/// The items of the list opened at `open`: their first and last token.
pub(crate) fn items(tokens: &[(Token, usize, usize)], open: usize) -> Vec<(usize, usize)> {
    let close = closing(tokens, open);
    let mut out = Vec::new();
    let mut index = open + 1;
    while index < close {
        let start = index;
        let end = match tokens[index].0 {
            Token::Punct('(' | '[' | '{') => closing(tokens, index),
            _ => index,
        };
        out.push((start, end));
        index = end + 1;
        if tokens.get(index).is_some_and(|(token, ..)| *token == Token::Punct(',')) {
            index += 1;
        }
    }
    out
}

pub(crate) fn indent_of(text: &str, at: usize) -> String {
    let line = text[..at].rfind('\n').map_or(0, |start| start + 1);
    text[line..at].chars().take_while(|c| c.is_whitespace()).collect()
}

/// The start of the line when only spaces stand before `at` on it, else `at`.
pub(crate) fn line_start_if_alone(text: &str, at: usize) -> usize {
    let line = text[..at].rfind('\n').map_or(0, |start| start + 1);
    if text[line..at].trim().is_empty() { line } else { at }
}
