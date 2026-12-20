//! `fauri loc export`: the texts as a table for translators, CSV or XLIFF.

use std::path::{Path, PathBuf};

use fauri_locale::Lang;

use crate::tables::Texts;
use crate::{Locales, csv, sheet, xliff};

/// The two kinds of tables for translators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// One file, a column per language: for a spreadsheet (Google Sheets, Excel).
    Csv,
    /// XLIFF 1.2, a file per target language: for translation tools.
    Xliff,
}

impl Format {
    /// By name (`csv`, `xliff`) or by a file's extension (`.csv`, `.xlf`, `.xliff`).
    pub fn parse(name: &str) -> Option<Self> {
        match name.rsplit('.').next().unwrap_or(name).to_ascii_lowercase().as_str() {
            "csv" => Some(Self::Csv),
            "xliff" | "xlf" => Some(Self::Xliff),
            _ => None,
        }
    }
}

/// Writes the table(s) of the source and `langs` (all translations when empty). `out`: the
/// CSV file, or the XLIFF file (one language) or folder; by default the project folder,
/// `texts.csv` or `texts-<lang>.xlf`. The files written.
pub fn export(locales: &Locales, format: Format, out: Option<&Path>, langs: &[Lang]) -> Result<Vec<PathBuf>, String> {
    let texts = Texts::load(locales)?;
    for lang in langs {
        if texts.manifest.language(lang).is_none() {
            return Err(format!("{lang} is not a language of this project (`fauri loc add {lang}`)"));
        }
    }
    let langs = if langs.is_empty() { texts.translations() } else { langs.to_vec() };
    let sheet = sheet(locales, &texts, &langs);
    let save = |path: &Path, text: &str| -> Result<PathBuf, String> {
        if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
            std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
        }
        // As written: CSV rows end in CRLF, which spreadsheets expect.
        std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(path.to_path_buf())
    };
    match format {
        Format::Csv => Ok(vec![save(&out.map_or_else(|| locales.root.join("texts.csv"), Path::to_path_buf), &csv::write(&sheet))?]),
        Format::Xliff => {
            let single = out.filter(|path| Format::parse(&path.to_string_lossy()) == Some(Format::Xliff));
            if single.is_some() && sheet.langs.len() != 2 {
                return Err("one .xlf file holds one target language: name a folder, or one --lang".to_owned());
            }
            (1..sheet.langs.len()).map(|target| {
                let path = single.map(Path::to_path_buf).unwrap_or_else(|| out.unwrap_or(&locales.root).join(format!("texts-{}.xlf", sheet.langs[target])));
                save(&path, &xliff::write(&sheet, target))
            }).collect()
        }
    }
}
