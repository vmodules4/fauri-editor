//! The rows of a sheet made of the texts: the source's messages in file order, a select split
//! into a row per form when every language's text has the same simple select.

use fauri_locale::tools::{FORMS, Message, Part};
use fauri_locale::{Lang, plural_categories};

use crate::sheet::{NO_FORM, Row, RowKey, Sheet};
use crate::state::{Standing, State};
use crate::tables::Texts;
use crate::Locales;

/// The sheet of `langs` (the source and these translations).
pub fn sheet(locales: &Locales, texts: &Texts, langs: &[Lang]) -> Sheet {
    let source = texts.source().clone();
    let langs: Vec<Lang> = std::iter::once(source.clone()).chain(langs.iter().filter(|lang| **lang != source).cloned()).collect();
    let messages: Vec<Vec<(String, Message)>> = langs.iter().map(|lang| texts.messages(lang)).collect();
    let states: Vec<State> = langs.iter().map(|lang| State::load(&locales.state_file(&lang.to_string())).unwrap_or_default()).collect();
    let mut rows = Vec::new();
    for table in &texts.manifest.tables {
        let file = locales.show(&locales.table_file(&source.to_string(), table));
        for (_, original) in messages[0].iter().filter(|(found, _)| *found == file) {
            let found: Vec<Option<&Message>> = messages.iter().map(|list| list.iter().find(|(_, message)| message.key == original.key).map(|(_, message)| message)).collect();
            let stale: Vec<bool> = found.iter().zip(&states).map(|(message, state)| message.is_some_and(|message| state.standing(&original.key, &original.fingerprint, &message.fingerprint) == Standing::Stale)).collect();
            let start = rows.len();
            for part in &original.parts {
                let parts: Vec<Option<&Part>> = found.iter().map(|message| message.and_then(|message| message.parts.iter().find(|other| other.attribute == part.attribute))).collect();
                rows.extend(part_rows(table, &original.key, part, &parts, &langs, &stale));
            }
            if let Some(first) = rows.get_mut(start) {
                first.comment = comment(original);
            }
            for row in rows[start..].iter_mut().filter(|row| row.key.attribute.is_none()) {
                row.max = original.max;
            }
        }
    }
    Sheet { langs, rows }
}

fn part_rows(table: &str, id: &str, part: &Part, parts: &[Option<&Part>], langs: &[Lang], stale: &[bool]) -> Vec<Row> {
    let key = |form: Option<String>| RowKey { id: id.to_owned(), attribute: part.attribute.clone(), form };
    let row = |key, cells: Vec<String>, source_text| Row { table: table.to_owned(), key, cells, stale: stale.to_vec(), source_text, ..Default::default() };
    let Some(forms) = part.forms.as_ref().filter(|forms| parts.iter().flatten().all(|other| other.forms.as_ref().is_some_and(|other| other.selector == forms.selector))) else {
        let cells: Vec<String> = parts.iter().map(|other| other.map(|other| other.text.clone()).unwrap_or_default()).collect();
        return vec![row(key(None), cells, part.text.clone())];
    };
    let own = |index: usize| -> Vec<String> {
        let mut keys: Vec<String> = parts[index].and_then(|other| other.forms.as_ref()).map(|other| other.forms.iter().map(|(key, _)| key.clone()).collect()).unwrap_or_default();
        if forms.plural {
            keys.extend(plural_categories(&langs[index], forms.ordinal).into_iter().map(str::to_owned));
        }
        keys
    };
    let mut keys: Vec<String> = Vec::new();
    for key in (0..langs.len()).flat_map(own) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    if forms.plural {
        // Numbers first, then the forms in CLDR's order.
        keys.sort_by_key(|key| FORMS.iter().position(|form| form == key).map_or((0, key.clone()), |at| (1, format!("{at}"))));
    }
    let default_text = forms.forms.iter().find(|(key, _)| *key == forms.default).map(|(_, text)| text.clone()).unwrap_or_default();
    keys.iter().map(|form| {
        let cells: Vec<String> = (0..langs.len()).map(|index| {
            let text = parts[index].and_then(|other| other.forms.as_ref()).and_then(|other| other.forms.iter().find(|(key, _)| key == form)).map(|(_, text)| text.clone());
            match text {
                Some(text) => text,
                None if forms.plural && FORMS.contains(&form.as_str()) && !own(index).contains(form) => NO_FORM.to_owned(),
                None => String::new(),
            }
        }).collect();
        let source_text = if cells[0] == NO_FORM || cells[0].is_empty() { default_text.clone() } else { cells[0].clone() };
        row(key(Some(form.clone())), cells, source_text)
    }).collect()
}

/// The group's comment (`## …`, first message only), the message's own without `max:`, and
/// for a term a word on what it is.
fn comment(message: &Message) -> String {
    let own: Vec<&str> = message.comment.as_deref().unwrap_or_default().lines().filter(|line| !line.trim().starts_with("max:")).collect();
    let mut lines: Vec<String> = message.group.iter().map(|group| format!("## {group}")).collect();
    if message.key.starts_with('-') {
        lines.push("Term: a word other texts use; keep it the same everywhere.".to_owned());
    }
    lines.extend(own.into_iter().map(str::to_owned));
    lines.join("\n")
}
