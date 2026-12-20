//! A sheet as CSV (RFC 4180): UTF-8 with a BOM so Excel reads the letters right, CRLF between
//! rows, LF inside a quoted cell. Columns: `table, key, comment, max`, the source language,
//! the translations. The table column lets a translator sort the rows and still round-trip.

use fauri_locale::Lang;

use crate::sheet::{Row, RowKey, Sheet, column};

/// The columns before the languages.
pub const FIXED: [&str; 4] = ["table", "key", "comment", "max"];

pub fn write(sheet: &Sheet) -> String {
    let mut out = String::from("\u{feff}");
    let header: Vec<String> = FIXED.iter().map(|name| name.to_string()).chain(sheet.langs.iter().map(Lang::to_string)).collect();
    line(&mut out, &header);
    for row in &sheet.rows {
        let fixed = [row.table.clone(), row.key.to_string(), row.comment.clone(), row.max.map(|max| max.to_string()).unwrap_or_default()];
        line(&mut out, &fixed.into_iter().chain(row.cells.iter().cloned()).collect::<Vec<_>>());
    }
    out
}

fn line(out: &mut String, cells: &[String]) {
    let quoted: Vec<String> = cells.iter().map(|cell| match cell.contains([',', '"', '\n', '\r']) || cell.starts_with(' ') || cell.ends_with(' ') {
        true => format!("\"{}\"", cell.replace('"', "\"\"")),
        false => cell.clone(),
    }).collect();
    out.push_str(&quoted.join(","));
    out.push_str("\r\n");
}

/// Reads a sheet; refused (with the row) when the header or a key is not as `write` makes
/// them. Each row keeps its spreadsheet row number (the header is row 1).
pub fn read(text: &str) -> Result<Sheet, String> {
    let records = records(text.strip_prefix('\u{feff}').unwrap_or(text))?;
    let Some(header) = records.first() else { return Err("the file is empty".to_owned()) };
    if header.len() < FIXED.len() + 1 || header[..FIXED.len()] != FIXED {
        return Err(format!("row 1: the columns must start with {}, then the languages", FIXED.join(", ")));
    }
    let mut langs = Vec::new();
    for (index, id) in header.iter().enumerate().skip(FIXED.len()) {
        langs.push(Lang::parse(id.trim()).map_err(|error| format!("row 1, column {}: {id:?} is not a language: {error}", column(index)))?);
    }
    let mut rows = Vec::new();
    for (index, record) in records.iter().enumerate().skip(1) {
        if record.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        let place = index + 1;
        let key = RowKey::parse(record.get(1).map(String::as_str).unwrap_or_default()).ok_or_else(|| format!("row {place}, column B: {:?} is not a key", record.get(1).cloned().unwrap_or_default()))?;
        let cells: Vec<String> = (0..langs.len()).map(|lang| record.get(FIXED.len() + lang).cloned().unwrap_or_default()).collect();
        let max = record.get(3).and_then(|max| max.trim().parse().ok());
        rows.push(Row { table: record[0].trim().to_owned(), key, comment: record.get(2).cloned().unwrap_or_default(), max, stale: vec![false; cells.len()], source_text: cells[0].clone(), cells, place });
    }
    Ok(Sheet { langs, rows })
}

/// The records of a CSV text, cells unquoted. A quote inside an unquoted cell is taken as is.
fn records(text: &str) -> Result<Vec<Vec<String>>, String> {
    let (mut records, mut record, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut chars = text.chars().peekable();
    let (mut quoted, mut row) = (false, 1);
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            (true, '"') => quoted = false,
            (true, '\r') if chars.peek() == Some(&'\n') => {}
            (true, c) => cell.push(c),
            (false, '"') if cell.is_empty() => quoted = true,
            (false, ',') => record.push(std::mem::take(&mut cell)),
            (false, '\r') if chars.peek() == Some(&'\n') => {}
            (false, '\n') => {
                record.push(std::mem::take(&mut cell));
                records.push(std::mem::take(&mut record));
                row += 1;
            }
            (false, c) => cell.push(c),
        }
    }
    if quoted {
        return Err(format!("row {row}: a quote is never closed"));
    }
    if !cell.is_empty() || !record.is_empty() {
        record.push(cell);
        records.push(record);
    }
    Ok(records)
}
