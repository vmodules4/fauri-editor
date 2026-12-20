//! The cells of one message in one language put back into its parts: plural rows into one
//! select with the language's own forms, each cell checked on its own so a problem names
//! its row.

use fauri_locale::tools::{Forms, Message, Part, build, read};
use fauri_locale::{Lang, plural_categories};

use crate::sheet::{NO_FORM, Row};

/// Says where a cell is: `row 12, column F` or `line 40`.
pub(crate) type Place<'a> = &'a dyn Fn(&Row) -> String;

/// For each part of the source message (value, attributes): the language's part, `None`
/// when its cells are empty. Every problem found, with its place.
pub(crate) fn parts(source: &Message, rows: &[&Row], column: usize, lang: &Lang, place: Place) -> Result<Vec<Option<Part>>, Vec<String>> {
    let mut problems = Vec::new();
    for row in rows {
        let known = source.parts.iter().find(|part| part.attribute == row.key.attribute);
        match known {
            None => problems.push(format!("{}: \"{}\" has no part {}", place(row), source.key, row.key.part())),
            Some(part) if row.key.form.is_some() && part.forms.is_none() => problems.push(format!("{}: the source text of {} has no forms", place(row), row.key.part())),
            Some(part) if row.key.form.is_none() && part.forms.is_some() => problems.push(format!("{}: {} is split into forms: give the form, `{} [one]`", place(row), row.key.part(), row.key.part())),
            _ => {}
        }
    }
    let filled = |row: &&&Row| !row.cells[column].trim().is_empty() && row.cells[column].trim() != NO_FORM;
    for row in rows.iter().filter(filled) {
        if let Err(why) = build("x", &[Part { attribute: None, text: row.cells[column].trim().to_owned(), forms: None }]) {
            problems.push(format!("{}: {}", place(row), why.trim_start_matches("\"x\" would not parse: ")));
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut out = Vec::new();
    for part in &source.parts {
        let mine: Vec<&&Row> = rows.iter().filter(|row| row.key.attribute == part.attribute).filter(filled).collect();
        if mine.is_empty() {
            out.push(None);
            continue;
        }
        let Some(forms) = &part.forms else {
            out.push(Some(Part { attribute: part.attribute.clone(), text: mine[0].cells[column].trim().to_owned(), forms: None }));
            continue;
        };
        let wanted = if forms.plural { plural_categories(lang, forms.ordinal) } else { Vec::new() };
        // A form the language does not have is never chosen: its cell is left alone.
        let given: Vec<(String, String)> = mine.iter().filter_map(|row| row.key.form.clone().map(|form| (form, row.cells[column].trim().to_owned())))
            .filter(|(form, _)| !forms.plural || wanted.contains(&form.as_str()) || form.parse::<f64>().is_ok()).collect();
        for missing in wanted.iter().filter(|form| **form != "other" && !given.iter().any(|(key, _)| key == *form)) {
            let at = rows.iter().find(|row| row.key.attribute == part.attribute && row.key.form.as_deref() == Some(missing)).unwrap_or(mine[0]);
            problems.push(format!("{}: no [{missing}] form of {}, which {lang} needs", place(at), part.attribute.as_ref().map_or(source.key.clone(), |name| format!("{}.{name}", source.key))));
        }
        let default = match forms.plural {
            true => wanted.iter().rev().find(|form| given.iter().any(|(key, _)| key == *form)).map(|form| form.to_string()),
            false => given.iter().find(|(key, _)| *key == forms.default).or(given.first()).map(|(key, _)| key.clone()),
        };
        let default = default.or_else(|| given.first().map(|(key, _)| key.clone())).unwrap_or_default();
        let new = Forms { selector: forms.selector.clone(), default, plural: forms.plural, ordinal: forms.ordinal, forms: given };
        out.push(Some(Part { attribute: part.attribute.clone(), text: String::new(), forms: Some(new) }));
    }
    match problems.is_empty() {
        true => Ok(out),
        false => Err(problems),
    }
}

/// The entry of these parts; refused when it does not parse or uses a value the source
/// text does not have (`check_values`: not for the source language itself).
pub(crate) fn entry(source: &Message, parts: &[Part], rows: &[&Row], place: Place, check_values: bool) -> Result<String, Vec<String>> {
    let first = rows[0];
    let entry = build(&source.key, parts).map_err(|why| vec![format!("{}: {why}", place(first))])?;
    let read = read(&entry);
    let variables = read.messages.first().map(|message| message.variables.clone()).unwrap_or_default();
    let unknown: Vec<String> = variables.iter().filter(|name| check_values && !source.variables.contains(name)).map(|name| {
        let at = rows.iter().find(|row| row.cells.iter().any(|cell| cell.contains(&format!("${name}")))).unwrap_or(&first);
        format!("{}: ${name} is not a value of the source text of \"{}\" ({})", place(at), source.key, source.variables.iter().map(|name| format!("${name}")).collect::<Vec<_>>().join(", "))
    }).collect();
    match unknown.is_empty() {
        true => Ok(entry),
        false => Err(unknown),
    }
}

/// Whether two parts say the same, however Fluent lays them out (text around a select is
/// part of each form).
pub(crate) fn same(one: &Part, other: &Part) -> bool {
    let sorted = |forms: &Forms| {
        let mut list = forms.forms.clone();
        list.sort();
        (forms.selector.clone(), forms.default.clone(), list)
    };
    one.attribute == other.attribute && match (&one.forms, &other.forms) {
        (Some(one), Some(other)) => sorted(one) == sorted(other),
        (None, None) => one.text == other.text,
        _ => false,
    }
}
