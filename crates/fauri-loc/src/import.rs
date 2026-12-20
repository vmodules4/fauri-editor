//! `fauri loc import`: a table from translators back into the `.ftl` files. Only messages
//! whose text changed are written, in place; a new one goes where it stands in the source
//! file. An empty cell is "not translated": it removes nothing unless asked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fauri_locale::Lang;
use fauri_locale::tools::{Part, insert_entry, read, remove_entry, set_entry};
use serde::Serialize;

use crate::assemble::{self, Place};
use crate::export::Format;
use crate::sheet::{Row, Sheet, column};
use crate::tables::Texts;
use crate::{Locales, csv, mark, project, xliff};

/// What `import` may do.
#[derive(Clone, Debug, Default)]
pub struct ImportOptions {
    /// Only these languages of the table; all when empty.
    pub langs: Vec<Lang>,
    /// Say what would change; write nothing.
    pub dry_run: bool,
    /// Take the source language's column too (it is never taken otherwise).
    pub source: bool,
    /// An empty cell removes the translation there is.
    pub clear_empty: bool,
}

/// What `import` found and did.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Imported {
    /// Language and key of each message written (or that would be).
    pub changed: Vec<(String, String)>,
    pub removed: Vec<(String, String)>,
    /// Each with its row (CSV) or line (XLIFF); the message it is about is left as it was.
    pub problems: Vec<String>,
    pub files: Vec<String>,
}

/// Imports a `.csv`, `.xlf` or `.xliff` file.
pub fn import(locales: &Locales, file: &Path, options: &ImportOptions) -> Result<Imported, String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    match Format::parse(&file.to_string_lossy()) {
        Some(Format::Csv) => import_sheet(locales, &csv::read(&text)?, Format::Csv, options),
        Some(Format::Xliff) => import_sheet(locales, &xliff::read(&text)?, Format::Xliff, options),
        None => Err(format!("{}: a .csv, .xlf or .xliff file, please", file.display())),
    }
}

pub fn import_sheet(locales: &Locales, sheet: &Sheet, format: Format, options: &ImportOptions) -> Result<Imported, String> {
    let texts = Texts::load(locales)?;
    if sheet.langs.first() != Some(texts.source()) {
        return Err(format!("the table's first language must be the source language, {}", texts.source()));
    }
    for lang in &options.langs {
        if !sheet.langs.contains(lang) {
            return Err(format!("the table has no column for {lang}"));
        }
    }
    let mut done = Imported::default();
    for (index, lang) in sheet.langs.iter().enumerate() {
        let taken = if index == 0 { options.source } else { options.langs.is_empty() || options.langs.contains(lang) };
        if !taken {
            continue;
        }
        if texts.manifest.language(lang).is_none() {
            done.problems.push(format!("{lang} is not a language of this project: `fauri loc add {lang}` first"));
            continue;
        }
        let place = |row: &Row| match format {
            Format::Csv => format!("row {}, column {}", row.place, column(csv::FIXED.len() + index)),
            Format::Xliff => format!("line {}", row.place),
        };
        language(locales, &texts, sheet, index, &place, options, &mut done)?;
    }
    Ok(done)
}

fn language(locales: &Locales, texts: &Texts, sheet: &Sheet, column: usize, place: Place, options: &ImportOptions, done: &mut Imported) -> Result<(), String> {
    let (lang, source_lang) = (&sheet.langs[column], texts.source());
    let mut groups: BTreeMap<(String, String), Vec<&Row>> = BTreeMap::new();
    for row in &sheet.rows {
        groups.entry((row.table.clone(), row.key.id.clone())).or_default().push(row);
    }
    let mut files: BTreeMap<PathBuf, (String, String)> = BTreeMap::new();
    let mut written: Vec<String> = Vec::new();
    for ((table, id), rows) in groups {
        if !texts.manifest.tables.contains(&table) {
            done.problems.push(format!("{}: there is no table {table:?} (locales.ron, `tables`)", place(rows[0])));
            continue;
        }
        let source_file = locales.table_file(&source_lang.to_string(), &table);
        let source_text = std::fs::read_to_string(&source_file).unwrap_or_default();
        let order: Vec<String> = read(&source_text).messages.into_iter().map(|message| message.key).collect();
        let Some(source) = read(&source_text).messages.into_iter().find(|message| message.key == id) else {
            done.problems.push(format!("{}: \"{id}\" is not in {}", place(rows[0]), locales.show(&source_file)));
            continue;
        };
        let path = locales.table_file(&lang.to_string(), &table);
        let (_, text) = files.entry(path.clone()).or_insert_with(|| {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            (text.clone(), text)
        });
        let existing = read(text).messages.into_iter().find(|message| message.key == id);
        let new = match assemble::parts(&source, &rows, column, lang, place) {
            Ok(new) => new,
            Err(problems) => {
                done.problems.extend(problems);
                continue;
            }
        };
        let old_parts = existing.as_ref().map(|message| message.parts.clone()).unwrap_or_default();
        let old = |attribute: &Option<String>| old_parts.iter().find(|part| part.attribute == *attribute).cloned();
        let mut merged: Vec<Part> = source.parts.iter().zip(new).filter_map(|(part, new)| new.or_else(|| (!options.clear_empty).then(|| old(&part.attribute)).flatten())).collect();
        merged.extend(old_parts.iter().filter(|part| !source.parts.iter().any(|known| known.attribute == part.attribute)).cloned());
        let unchanged = merged.len() == old_parts.len() && merged.iter().all(|one| old_parts.iter().any(|other| assemble::same(one, other)));
        if unchanged {
            continue;
        }
        if merged.is_empty() || merged.iter().all(|part| part.attribute.is_some()) && source.has_value {
            if existing.is_some() && options.clear_empty && merged.is_empty() {
                *text = remove_entry(text, &id)?;
                done.removed.push((lang.to_string(), id.clone()));
            } else if !merged.is_empty() {
                done.problems.push(format!("{}: the text of \"{id}\" is empty while its other parts are not", place(rows[0])));
            }
            continue;
        }
        let entry = match assemble::entry(&source, &merged, &rows, place, column != 0) {
            Ok(entry) => entry,
            Err(problems) => {
                done.problems.extend(problems);
                continue;
            }
        };
        let changed = match existing {
            Some(_) => set_entry(text, &entry),
            None => {
                let present: Vec<String> = read(text).messages.into_iter().map(|message| message.key).collect();
                let before = order.iter().take_while(|key| **key != id).filter(|key| present.contains(key)).last();
                insert_entry(text, &entry, before.map(String::as_str))
            }
        };
        *text = changed.map_err(|error| format!("{}: {error}", locales.show(&path)))?;
        done.changed.push((lang.to_string(), id.clone()));
        written.push(id);
    }
    for (path, (_, after)) in files.into_iter().filter(|(_, (before, after))| before != after) {
        if !options.dry_run {
            project::write(&path, &after)?;
        }
        done.files.push(locales.show(&path));
    }
    if !options.dry_run && column != 0 && !written.is_empty() {
        mark::mark(locales, lang, &written)?;
    }
    Ok(())
}
