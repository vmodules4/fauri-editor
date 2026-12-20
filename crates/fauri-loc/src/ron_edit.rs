//! Changes to `locales.ron` made in its text, so the author's comments, order and layout
//! stay: a list's items added or removed, a language added. The result is read again and
//! refused unless it says what was meant; a file that does not read is never touched.

use fauri_locale::Manifest;

use crate::ron_tokens::{Token, closing, field, indent_of, items, line_start_if_alone, outer, tokens};

/// `text` with the list at token `open` holding `wanted` (strings) in this order: kept items
/// stay where they are, missing ones go after the last, others are removed.
fn set_strings(text: &str, open: usize, wanted: &[String]) -> String {
    let tokens = tokens(text);
    let present = items(&tokens, open);
    let names: Vec<&str> = present.iter().map(|(start, _)| match tokens[*start].0 { Token::Str(value) => value, _ => "" }).collect();
    let mut out = text.to_owned();
    // Removals from the end, so earlier offsets hold.
    for (index, (start, end)) in present.iter().enumerate().rev() {
        if wanted.iter().any(|name| name == names[index]) {
            continue;
        }
        let mut from = line_start_if_alone(text, tokens[*start].1);
        let comma = tokens.get(end + 1).is_some_and(|(token, ..)| *token == Token::Punct(','));
        let mut to = if comma { tokens[end + 1].2 } else { tokens[*end].2 };
        if from < tokens[*start].1 {
            // Alone on its line: the line goes.
            to = text[to..].find('\n').map_or(text.len(), |line| to + line + 1);
        } else if !comma && *start > open + 1 && tokens[start - 1].0 == Token::Punct(',') {
            // The last of a one-line list: the comma before it goes.
            from = tokens[start - 1].1;
        } else {
            to += text[to..].len() - text[to..].trim_start_matches(' ').len();
        }
        out.replace_range(from..to, "");
    }
    let added: Vec<String> = wanted.iter().filter(|name| !names.contains(&name.as_str())).map(|name| format!("{name:?}")).collect();
    insert_items(&out, open, &added)
}

/// Adds raw item texts at the end of the list opened at token `open` of `text`.
fn insert_items(text: &str, open: usize, added: &[String]) -> String {
    if added.is_empty() {
        return text.to_owned();
    }
    let tokens = tokens(text);
    let close = closing(&tokens, open);
    let present = items(&tokens, open);
    let (open_at, close_at) = (tokens[open].2, tokens[close].1);
    let multiline = text[open_at..close_at].contains('\n');
    let mut out = text.to_owned();
    match present.last() {
        None if multiline => {
            let indent = indent_of(text, tokens[open].1) + "    ";
            let lines: String = added.iter().map(|item| format!("\n{indent}{item},")).collect();
            out.insert_str(open_at, &lines);
        }
        None => out.insert_str(open_at, &added.join(", ")),
        Some((_, end)) => {
            let comma = tokens.get(end + 1).is_some_and(|(token, ..)| *token == Token::Punct(','));
            let at = if comma { tokens[end + 1].2 } else { tokens[*end].2 };
            let at = if multiline { past_comment(text, at) } else { at };
            let inserted = match multiline {
                true => {
                    let indent = indent_of(text, tokens[present.last().map_or(open, |(start, _)| *start)].1);
                    let lines: String = added.iter().map(|item| format!("\n{indent}{item},")).collect();
                    if comma { lines } else { format!(",{lines}") }
                }
                false if comma => added.iter().map(|item| format!(" {item},")).collect(),
                false => added.iter().map(|item| format!(", {item}")).collect(),
            };
            out.insert_str(at, &inserted);
        }
    }
    out
}

/// The text with `tables: [...]` holding `tables`; the field is added when absent.
pub fn set_tables(text: &str, tables: &[String]) -> Result<String, String> {
    edit(text, |text| {
        let tokens = tokens(text);
        let outer = outer(&tokens).ok_or("no ( … )")?;
        match field(&tokens, outer, "tables") {
            Some(open) => Ok(set_strings(text, open, tables)),
            None => Ok(add_field(text, outer, &format!("tables: [{}]", quoted(tables)))),
        }
    }, |manifest| manifest.tables == tables)
}

/// The text with the `assets` of language `lang` holding `assets`.
pub fn set_assets(text: &str, lang: &str, assets: &[String]) -> Result<String, String> {
    let lang_id = lang.to_owned();
    edit(text, |text| {
        let tokens = tokens(text);
        let outer = outer(&tokens).ok_or("no ( … )")?;
        let languages = field(&tokens, outer, "languages").ok_or("no `languages`")?;
        let entry = items(&tokens, languages).into_iter().map(|(start, _)| start).find(|start| field(&tokens, *start, "id").is_some_and(|id| tokens[id].0 == Token::Str(&lang_id))).ok_or_else(|| format!("no language \"{lang_id}\""))?;
        match field(&tokens, entry, "assets") {
            Some(open) => Ok(set_strings(text, open, assets)),
            None if assets.is_empty() => Ok(text.to_owned()),
            None => Ok(add_field(text, entry, &format!("assets: [{}]", quoted(assets)))),
        }
    }, |manifest| manifest.languages.iter().any(|entry| entry.id.to_string() == lang && entry.assets == assets))
}

/// The text with a language added at the end of `languages`.
pub fn add_language(text: &str, lang: &str, name: &str) -> Result<String, String> {
    let item = format!("(id: {lang:?}, name: {name:?})");
    edit(text, |text| {
        let tokens = tokens(text);
        let outer = outer(&tokens).ok_or("no ( … )")?;
        let languages = field(&tokens, outer, "languages").ok_or("no `languages`")?;
        Ok(insert_items(text, languages, std::slice::from_ref(&item)))
    }, |manifest| manifest.languages.last().is_some_and(|entry| entry.id.to_string() == lang && entry.name == name))
}

/// `, name: value` before the closing bracket of the struct opened at token `open`.
fn add_field(text: &str, open: usize, field: &str) -> String {
    let tokens = tokens(text);
    let close = closing(&tokens, open);
    let last = &tokens[close - 1];
    let mut out = text.to_owned();
    match (last.0 == Token::Punct(','), text[tokens[open].2..tokens[close].1].contains('\n')) {
        (comma, true) => {
            let indent = indent_of(text, tokens[open + 1].1);
            out.insert_str(past_comment(text, last.2), &format!("{}\n{indent}{field},", if comma { "" } else { "," }));
        }
        (true, false) => out.insert_str(last.2, &format!(" {field}")),
        (false, false) => out.insert_str(last.2, &format!(", {field}")),
    }
    out
}

/// The end of the line when only a `//` comment follows `at` on it: a line's comment stays on
/// its line.
fn past_comment(text: &str, at: usize) -> usize {
    let line_end = text[at..].find('\n').map_or(text.len(), |end| at + end);
    let rest = text[at..line_end].trim();
    if rest.starts_with("//") { line_end } else { at }
}

fn quoted(items: &[String]) -> String {
    items.iter().map(|item| format!("{item:?}")).collect::<Vec<_>>().join(", ")
}

/// Runs a change on a file that reads, and keeps it only if the result reads and is right.
fn edit(text: &str, change: impl FnOnce(&str) -> Result<String, String>, right: impl Fn(&Manifest) -> bool) -> Result<String, String> {
    let text = text.replace("\r\n", "\n");
    Manifest::parse(&text).map_err(|error| format!("{error}: fix it first, nothing was changed"))?;
    let out = change(&text)?;
    match Manifest::parse(&out) {
        Ok(manifest) if right(&manifest) => Ok(out),
        _ => Err("locales.ron could not be changed safely: change it by hand".to_owned()),
    }
}
