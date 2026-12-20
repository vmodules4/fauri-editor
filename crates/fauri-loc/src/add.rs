//! `fauri loc init` and `fauri loc add`: localization started in a project, a language added.

use fauri_locale::{Lang, MANIFEST_FILE};

use crate::project::write;
use crate::{Locales, ron_edit};

/// The table a new project starts with.
pub const FIRST_TABLE: &str = "ui";

/// Starts localization: `locales.ron` with the source language and one empty table.
/// Refused when the project has `locales.ron` already. The files made.
pub fn init(locales: &Locales, source: &Lang, name: &str) -> Result<Vec<String>, String> {
    if locales.exists() {
        return Err(format!("{} exists already: add languages with `fauri loc add`", locales.show(&locales.manifest_file())));
    }
    let manifest = format!("// The game's languages, its tables of texts and their fonts (see the engine's docs/localization-design.md).\n(\n    // The language the texts are written in first; every key exists in it.\n    source: {:?},\n    languages: [\n        (id: {:?}, name: {name:?}),\n    ],\n    // The files of every language: <lang>/{FIRST_TABLE}.ftl.\n    tables: [{FIRST_TABLE:?}],\n    // Font files by role (\"body\", \"title\"), and those built into code by role.\n    fonts: {{}},\n    built_in: {{}},\n)\n", source.to_string(), source.to_string());
    fauri_locale::Manifest::parse(&manifest).map_err(|error| error.to_string())?;
    let table = locales.table_file(&source.to_string(), FIRST_TABLE);
    write(&locales.manifest_file(), &manifest)?;
    if !table.exists() {
        write(&table, "")?;
    }
    Ok(vec![locales.show(&locales.manifest_file()), locales.show(&table)])
}

/// Adds a language: its folder with an empty file per table (existing files are kept) and
/// its entry at the end of `languages`. `name` is the language's own name ("Русский"). The
/// files made or changed.
pub fn add(locales: &Locales, lang: &Lang, name: &str) -> Result<Vec<String>, String> {
    let (text, manifest) = locales.manifest()?;
    if manifest.language(lang).is_some() {
        return Err(format!("{lang} is listed in {MANIFEST_FILE} already"));
    }
    if lang.is_pseudo() {
        return Err(format!("{lang} is a pseudo-language: it needs no files (`--lang {lang}`)"));
    }
    let changed = ron_edit::add_language(&text, &lang.to_string(), name)?;
    let mut made = Vec::new();
    for table in &manifest.tables {
        let file = locales.table_file(&lang.to_string(), table);
        if !file.exists() {
            write(&file, "")?;
            made.push(locales.show(&file));
        }
    }
    write(&locales.manifest_file(), &changed)?;
    made.push(locales.show(&locales.manifest_file()));
    Ok(made)
}
