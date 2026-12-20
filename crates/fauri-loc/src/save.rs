//! One entry of one language read as Fluent text and written back (the hub's "Texts"
//! screen): checked before it is written, its comments and the rest of the file kept, its
//! state brought up to date so a saved translation is no longer stale.

use fauri_locale::Lang;
use fauri_locale::tools::{self, Finding, Table};

use crate::Locales;
use crate::tables::Texts;
use crate::usage::Usage;

/// The entry `key` of `lang` as it is written (no comment): the file it is in, as findings
/// name files, and its text. `None` when the language does not have it.
pub fn entry_text(locales: &Locales, lang: &Lang, key: &str) -> Result<Option<(String, String)>, String> {
    let texts = Texts::load(locales)?;
    for table in texts.tables.iter().filter(|table| table.lang == *lang) {
        let Ok(spans) = tools::entry_spans(&table.text) else { continue };
        if let Some(span) = spans.iter().find(|span| span.id == key) {
            let lines: Vec<&str> = table.text.lines().collect();
            return Ok(Some((table.file.clone(), lines[span.line..span.end.min(lines.len())].join("\n"))));
        }
    }
    Ok(None)
}

/// Writes `entry` (Fluent text of the one message `key`) into `lang`: in place of the old one,
/// else at the end of the table the source language has the key in. A message that the
/// checks find broken (syntax, an unknown `$value`, markup, plural forms) is not written:
/// the errors are the answer. The file written, as findings name files.
pub fn save_entry(locales: &Locales, lang: &Lang, key: &str, entry: &str) -> Result<String, Vec<String>> {
    let one = |error: String| vec![error];
    let texts = Texts::load(locales).map_err(one)?;
    if texts.manifest.language(lang).is_none() {
        return Err(one(format!("{lang} is not a language of this project")));
    }
    let ids: Vec<String> = tools::entry_spans(entry).map_err(one)?.into_iter().map(|span| span.id).collect();
    if ids != [key] {
        return Err(one(format!("the text must be the one message \"{key} = …\"")));
    }
    let file_of = |lang: &Lang| texts.tables.iter().find(|table| table.lang == *lang && tools::entry_spans(&table.text).is_ok_and(|spans| spans.iter().any(|span| span.id == key))).map(|table| table.file.clone());
    let path = match file_of(lang) {
        Some(file) => locales.root.join(file),
        None => {
            let source_file = file_of(texts.source()).ok_or_else(|| one(format!("the source language has no \"{key}\"")))?;
            let table = std::path::Path::new(&source_file).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            locales.table_file(&lang.to_string(), &table)
        }
    };
    let shown = locales.show(&path);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let new = tools::set_entry(&old, entry).map_err(one)?;
    let mut tables: Vec<Table> = texts.tables.iter().filter(|table| table.file != shown).cloned().collect();
    tables.push(Table { lang: lang.clone(), file: shown.clone(), text: new.clone() });
    let functions = Usage::scan(locales, Some(&texts)).code.functions;
    let before = tools::check(texts.source(), &texts.tables, &functions);
    let after = tools::check(texts.source(), &tables, &functions);
    let same = |one: &Finding, other: &Finding| one.code == other.code && one.file == other.file && one.key == other.key && one.text == other.text;
    let broken: Vec<String> = after.iter().filter(|finding| finding.is_error() && finding.file == shown && !before.iter().any(|old| same(old, finding))).map(|finding| finding.text.clone()).collect();
    if !broken.is_empty() {
        return Err(broken);
    }
    crate::write(&path, &new).map_err(one)?;
    match lang == texts.source() {
        true => crate::refresh(locales).map_err(one)?,
        false => crate::mark(locales, lang, &[key.to_owned()]).map_err(one)?,
    };
    Ok(shown)
}
