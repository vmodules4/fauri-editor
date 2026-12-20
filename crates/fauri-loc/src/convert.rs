//! `fauri loc convert`: a game's texts of before (flat JSON `{"key": "text {{name}}"}` or
//! tab-separated `key<TAB>text` lines) as a `.ftl` table, once.

use std::path::Path;

use fauri_locale::tools::{Piece, plain_entry, valid_id};
use serde::Serialize;

/// The table made and what did not go cleanly.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Converted {
    pub ftl: String,
    pub count: usize,
    /// Keys changed to be Fluent ids: old, new.
    pub renamed: Vec<(String, String)>,
    /// Each with its line in the input; the entry is left out.
    pub problems: Vec<String>,
}

/// `.json` by extension; anything else is read as tab-separated lines.
pub fn convert(path: &Path) -> Result<Converted, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let text = text.trim_start_matches('\u{feff}');
    let json = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    let pairs = if json { crate::json::flat(text)? } else { tab_separated(text) };
    let mut done = Converted::default();
    let mut ids: Vec<String> = Vec::new();
    for (line, key, value) in pairs {
        let value = match value {
            Ok(value) => value,
            Err(why) => {
                done.problems.push(format!("line {line}: {key:?}: {why}"));
                continue;
            }
        };
        let id = valid_id(&key);
        if ids.contains(&id) {
            done.problems.push(format!("line {line}: {key:?} becomes {id:?}, which an earlier key became too"));
            continue;
        }
        match plain_entry(&id, &pieces(&value)) {
            Ok(entry) => {
                if id != key {
                    done.renamed.push((key, id.clone()));
                }
                done.ftl.push_str(&entry);
                done.count += 1;
                ids.push(id);
            }
            Err(why) => done.problems.push(format!("line {line}: {why}")),
        }
    }
    Ok(done)
}

/// `{{name}}` is a value, the rest text.
fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(end) = rest[start..].find("}}").map(|end| start + end) else { break };
        if start > 0 {
            out.push(Piece::Text(&rest[..start]));
        }
        out.push(Piece::Value(rest[start + 2..end].trim()));
        rest = &rest[end + 2..];
    }
    if !rest.is_empty() || out.is_empty() {
        out.push(Piece::Text(rest));
    }
    out
}

/// `key<TAB>text` lines; blank lines and `#` lines skipped.
fn tab_separated(text: &str) -> Vec<(usize, String, Result<String, String>)> {
    let lines = text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'));
    lines.map(|(index, line)| match line.split_once('\t') {
        Some((key, value)) => (index + 1, key.trim().to_owned(), Ok(value.trim_end_matches('\r').to_owned())),
        None => (index + 1, line.to_owned(), Err("no tab between key and text".to_owned())),
    }).collect()
}
