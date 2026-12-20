//! A sheet as XLIFF 1.2, one file per target language: a `<file>` per table, a
//! `<trans-unit>` per row (`id` and `resname` the row key), the comment as `<note>`, `# max:`
//! as `maxwidth`. A form the target language does not have gets no unit.

use fauri_locale::Lang;

use crate::sheet::{NO_FORM, Row, RowKey, Sheet};

pub fn write(sheet: &Sheet, target: usize) -> String {
    let (source, lang) = (&sheet.langs[0], &sheet.langs[target]);
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff version=\"1.2\" xmlns=\"urn:oasis:names:tc:xliff:document:1.2\">\n");
    let mut tables: Vec<&str> = Vec::new();
    for row in &sheet.rows {
        if !tables.contains(&row.table.as_str()) {
            tables.push(&row.table);
        }
    }
    for table in tables {
        out.push_str(&format!("  <file original=\"{}\" source-language=\"{source}\" target-language=\"{lang}\" datatype=\"plaintext\">\n    <body>\n", escape(table)));
        for row in sheet.rows.iter().filter(|row| row.table == table && row.cells[target] != NO_FORM) {
            let key = escape(&row.key.to_string());
            let max = row.max.map(|max| format!(" maxwidth=\"{max}\" size-unit=\"char\"")).unwrap_or_default();
            let text = &row.cells[target];
            let state = match (text.is_empty(), row.stale[target]) {
                (true, _) => "needs-translation",
                (false, true) => "needs-review-translation",
                (false, false) => "translated",
            };
            out.push_str(&format!("      <trans-unit id=\"{key}\" resname=\"{key}\"{max}>\n        <source>{}</source>\n        <target state=\"{state}\">{}</target>\n", escape(&row.source_text), escape(text)));
            if !row.comment.is_empty() {
                out.push_str(&format!("        <note>{}</note>\n", escape(&row.comment)));
            }
            out.push_str("      </trans-unit>\n");
        }
        out.push_str("    </body>\n  </file>\n");
    }
    out.push_str("</xliff>\n");
    out
}

/// Reads the units back: a sheet of the source and the target language (from the file's
/// `target-language`), each row with the line of its unit.
pub fn read(text: &str) -> Result<Sheet, String> {
    let mut sheet = Sheet::default();
    let mut rest = 0;
    while let Some(start) = find_tag(text, rest, "file") {
        let end = text[start..].find("</file>").map_or(text.len(), |end| start + end);
        let head = &text[start..text[start..].find('>').map_or(end, |close| start + close)];
        let table = attribute(head, "original").unwrap_or_default();
        let line = |at: usize| text[..at].matches('\n').count() + 1;
        for (lang, name) in [(0, "source-language"), (1, "target-language")] {
            let id = attribute(head, name).ok_or_else(|| format!("line {}: <file> has no {name}", line(start)))?;
            let id = Lang::parse(&id).map_err(|error| format!("line {}: {id:?}: {error}", line(start)))?;
            match sheet.langs.get(lang) {
                None => sheet.langs.push(id),
                Some(known) if *known == id => {}
                Some(known) => return Err(format!("line {}: {name} {id} differs from {known} before it", line(start))),
            }
        }
        let mut at = start;
        while let Some(unit) = find_tag(&text[..end], at, "trans-unit") {
            let close = text[unit..end].find("</trans-unit>").map_or(end, |close| unit + close);
            let head = &text[unit..text[unit..].find('>').map_or(close, |stop| unit + stop)];
            let key = attribute(head, "resname").or_else(|| attribute(head, "id")).unwrap_or_default();
            let key = RowKey::parse(&key).ok_or_else(|| format!("line {}: {key:?} is not a key", line(unit)))?;
            let body = &text[unit..close];
            let target = element(body, "target").map_err(|why| format!("line {}: {why}", line(unit)))?;
            let source = element(body, "source").map_err(|why| format!("line {}: {why}", line(unit)))?;
            let cells = vec![source.clone(), target];
            sheet.rows.push(Row { table: table.clone(), key, place: line(unit), stale: vec![false; 2], source_text: source, cells, ..Default::default() });
            at = close;
        }
        rest = end;
    }
    if sheet.langs.len() < 2 {
        return Err("no <file> with a source-language and a target-language".to_owned());
    }
    Ok(sheet)
}

fn find_tag(text: &str, from: usize, name: &str) -> Option<usize> {
    let open = format!("<{name}");
    let mut at = from;
    while let Some(found) = text[at..].find(&open) {
        let start = at + found;
        if text[start + open.len()..].starts_with([' ', '>', '\n', '\r', '\t', '/']) {
            return Some(start);
        }
        at = start + open.len();
    }
    None
}

fn attribute(head: &str, name: &str) -> Option<String> {
    let mut at = 0;
    while let Some(found) = head[at..].find(&format!("{name}=")) {
        let start = at + found;
        let before = head[..start].chars().last();
        let value = &head[start + name.len() + 1..];
        if before.is_some_and(char::is_whitespace) && let Some(quote) = value.chars().next().filter(|quote| *quote == '"' || *quote == '\'') {
            return value[1..].find(quote).map(|end| unescape(&value[1..1 + end]));
        }
        at = start + name.len();
    }
    None
}

/// The text of the first `<name>` element: empty when it is absent or empty.
fn element(body: &str, name: &str) -> Result<String, String> {
    let Some(start) = find_tag(body, 0, name) else { return Ok(String::new()) };
    let open_end = body[start..].find('>').map(|end| start + end).ok_or("a tag is not closed")?;
    if body[..open_end].ends_with('/') {
        return Ok(String::new());
    }
    let close = body[open_end..].find(&format!("</{name}>")).map(|end| open_end + end).ok_or_else(|| format!("<{name}> is not closed"))?;
    let inner = &body[open_end + 1..close];
    if let Some(data) = inner.trim().strip_prefix("<![CDATA[").and_then(|data| data.strip_suffix("]]>")) {
        return Ok(data.to_owned());
    }
    if inner.contains('<') {
        return Err(format!("<{name}> holds XML tags: write markup as text (&lt;gold&gt;)"));
    }
    Ok(unescape(inner))
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find(';').map(|end| at + end);
        let entity = end.map(|end| &rest[at + 1..end]).unwrap_or_default();
        let c = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity.strip_prefix("#x").map(|hex| u32::from_str_radix(hex, 16)).or_else(|| entity.strip_prefix('#').map(str::parse)).and_then(Result::ok).and_then(char::from_u32),
        };
        match (c, end) {
            (Some(c), Some(end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[at + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}
