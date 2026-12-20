//! `fauri loc extract`: the tables brought in line with the code, scenes and files: keys the
//! code uses added to the source language, keys nobody uses listed (removed on request),
//! `tables` and `assets` of `locales.ron` set to what is on disk.

use fauri_locale::tools::{self, PLACEHOLDER, Part};
use serde::Serialize;

use crate::disk::Disk;
use crate::project::write;
use crate::tables::Texts;
use crate::usage::Usage;
use crate::{Locales, add, mark, ron_edit};

/// What `extract` found and did.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Extracted {
    /// Distinct keys code and scenes use.
    pub found: usize,
    /// Keys added to the source language: key, file.
    pub added: Vec<(String, String)>,
    /// Keys of the source language nobody uses: key, file, line.
    pub unused: Vec<(String, String, usize)>,
    pub removed: Vec<String>,
    /// `loc!` calls with a key built at run time: file, line.
    pub dynamic: Vec<(String, usize)>,
    /// What changed in `locales.ron` and on disk, as lines.
    pub changes: Vec<String>,
}

pub fn extract(locales: &Locales, remove_unused: bool) -> Result<Extracted, String> {
    let mut done = Extracted::default();
    lists(locales, &mut done)?;
    let texts = Texts::load(locales)?;
    let usage = Usage::scan(locales, Some(&texts));
    let source = texts.messages(texts.source());
    let mut bases: Vec<(String, bool, Vec<String>, Vec<String>)> = Vec::new();
    for found in usage.uses() {
        let (base, attribute) = found.key.split_once('.').map_or((found.key.as_str(), None), |(base, attribute)| (base, Some(attribute)));
        let index = bases.iter().position(|(known, ..)| known == base).unwrap_or_else(|| {
            bases.push((base.to_owned(), false, Vec::new(), Vec::new()));
            bases.len() - 1
        });
        let (_, value, attributes, values) = &mut bases[index];
        match attribute {
            Some(attribute) if !attributes.iter().any(|known| known == attribute) => attributes.push(attribute.to_owned()),
            Some(_) => {}
            None => *value = true,
        }
        values.extend(found.values.iter().filter(|name| !values.contains(name)).cloned().collect::<Vec<_>>());
    }
    done.found = bases.len();
    done.dynamic = usage.code.dynamic.clone();
    for (base, value, attributes, values) in &bases {
        let term = format!("-{base}");
        let existing = source.iter().find(|(_, message)| message.key == *base || message.key == term);
        let missing: Vec<&String> = attributes.iter().filter(|attribute| !existing.is_some_and(|(_, message)| message.attributes.contains(attribute))).collect();
        if existing.is_some() && missing.is_empty() {
            continue;
        }
        let file = match existing {
            Some((file, _)) => locales.root.join(file),
            None => locales.table_file(&texts.source().to_string(), &table_for(base, &texts)),
        };
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let entry = match existing {
            Some((_, message)) => with_attributes(&text, &message.key, &missing)?,
            None => new_entry(base, *value, attributes, values),
        };
        write(&file, &tools::set_entry(&text, &entry).map_err(|error| format!("{}: {error}", locales.show(&file)))?)?;
        let names = if existing.is_some() { missing.iter().map(|attribute| format!("{base}.{attribute}")).collect() } else { vec![base.clone()] };
        done.added.extend(names.into_iter().map(|key| (key, locales.show(&file))));
    }
    let texts = Texts::load(locales)?;
    let source = texts.messages(texts.source());
    let referenced: Vec<&String> = source.iter().flat_map(|(_, message)| &message.references).collect();
    for (file, message) in &source {
        let id = message.key.as_str();
        if !id.starts_with('-') && !usage.uses_key(id) && !referenced.iter().any(|reference| reference.split('.').next() == Some(id)) {
            done.unused.push((message.key.clone(), file.clone(), message.line));
        }
    }
    if remove_unused {
        for table in &texts.tables {
            let mut text = table.text.clone();
            for (key, ..) in &done.unused {
                if let Ok(out) = tools::remove_entry(&text, key) {
                    text = out;
                }
            }
            if text != table.text {
                write(&locales.root.join(&table.file), &text)?;
            }
        }
        done.removed = done.unused.drain(..).map(|(key, ..)| key).collect();
    }
    done.changes.extend(mark::refresh(locales)?.into_iter().map(|file| format!("{file}: brought up to date")));
    Ok(done)
}

/// `tables` and each language's `assets` set to the files on disk, and an empty file made
/// for a listed table a language lacks.
fn lists(locales: &Locales, done: &mut Extracted) -> Result<(), String> {
    let (text, manifest) = locales.manifest()?;
    let disk = Disk::scan(&locales.dir);
    let on_disk = disk.all_tables();
    let mut tables: Vec<String> = manifest.tables.iter().filter(|table| on_disk.contains(table)).cloned().collect();
    tables.extend(on_disk.iter().filter(|table| !manifest.tables.contains(table)).cloned());
    if tables.is_empty() {
        tables.push(add::FIRST_TABLE.to_owned());
    }
    let mut changed = text.clone();
    if tables != manifest.tables {
        done.changes.push(format!("locales.ron: tables {:?} -> {:?}", manifest.tables, tables));
        changed = ron_edit::set_tables(&changed, &tables)?;
    }
    for entry in &manifest.languages {
        let lang = entry.id.to_string();
        let found = disk.assets.get(&lang).cloned().unwrap_or_default();
        let mut assets: Vec<String> = entry.assets.iter().filter(|asset| found.contains(asset)).cloned().collect();
        assets.extend(found.iter().filter(|asset| !entry.assets.contains(asset)).cloned());
        if assets != entry.assets {
            done.changes.push(format!("locales.ron: assets of {lang} {:?} -> {:?}", entry.assets, assets));
            changed = ron_edit::set_assets(&changed, &lang, &assets)?;
        }
        for table in &tables {
            let file = locales.table_file(&lang, table);
            if !file.exists() {
                write(&file, "")?;
                done.changes.push(format!("{}: made, empty", locales.show(&file)));
            }
        }
    }
    if changed != text.replace("\r\n", "\n") {
        write(&locales.manifest_file(), &changed)?;
    }
    Ok(())
}

/// The table for a new key: the one with most keys of the same first word (`menu-` of
/// `menu-play`), else the table named like that word, else the first listed.
fn table_for(key: &str, texts: &Texts) -> String {
    let word = key.split('-').next().unwrap_or(key);
    let source = texts.source();
    let counts = texts.manifest.tables.iter().map(|table| {
        let file = format!("/{}/{table}.ftl", source);
        let count = texts.messages(source).iter().filter(|(found, message)| found.ends_with(&file) && message.key.trim_start_matches('-').split('-').next() == Some(word)).count();
        (count, table)
    });
    let best = counts.clone().filter(|(count, _)| *count > 0).max_by_key(|(count, _)| *count).map(|(_, table)| table.clone());
    best.or_else(|| texts.manifest.tables.iter().find(|table| *table == word).cloned()).or_else(|| texts.manifest.tables.first().cloned()).unwrap_or_else(|| add::FIRST_TABLE.to_owned())
}

/// `key = TODO { $n }` with `.attribute = TODO` lines.
fn new_entry(key: &str, value: bool, attributes: &[String], values: &[String]) -> String {
    let shown: String = values.iter().map(|name| format!(" {{ ${name} }}")).collect();
    let mut entry = match value {
        true => format!("{key} = {PLACEHOLDER}{shown}"),
        false => format!("{key} ="),
    };
    for attribute in attributes {
        entry.push_str(&format!("\n    .{attribute} = {PLACEHOLDER}"));
    }
    entry
}

/// The existing entry with placeholder attributes added.
fn with_attributes(text: &str, key: &str, missing: &[&String]) -> Result<String, String> {
    let span = tools::entry_spans(text)?.into_iter().find(|span| span.id == key).ok_or_else(|| format!("\"{key}\" not found"))?;
    let entry: Vec<&str> = text.lines().skip(span.line).take(span.end - span.line).collect();
    let mut parts = tools::parts(&entry.join("\n"))?;
    parts.extend(missing.iter().map(|attribute| Part { attribute: Some((*attribute).clone()), text: PLACEHOLDER.to_owned(), forms: None }));
    tools::build(key, &parts)
}
