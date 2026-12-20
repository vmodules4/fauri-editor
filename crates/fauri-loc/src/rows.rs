//! The keys of the source language as rows of the hub's "Texts" screen: each key with its
//! source text, its text in one language and how that translation stands; a search and a
//! filter over them.

use fauri_locale::Lang;
use fauri_locale::tools::Message;

use crate::Locales;
use crate::state::{Standing, State};
use crate::tables::Texts;

/// How a key stands in one language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowState {
    Translated,
    /// The language does not have it (in the source language: not written yet, `TODO`).
    Missing,
    /// The source text changed after the translation was made.
    Stale,
    /// The translation is the source text (as `fauri loc check` tells it), not marked
    /// `# same:` on purpose.
    Same,
}

impl RowState {
    /// Missing or stale: work left.
    pub fn is_open(self) -> bool {
        matches!(self, RowState::Missing | RowState::Stale)
    }
}

/// One key of the source language (a message or a term), seen in one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    /// The table it is in (`menu` of `en/menu.ftl`).
    pub table: String,
    /// Its source text on one line; a value shows as `{…}`.
    pub source: String,
    /// Its text in the language on one line, when the language has it.
    pub text: Option<String>,
    pub state: RowState,
}

/// Every key of the source language as it stands in `lang`, in the order of the tables.
pub fn rows(locales: &Locales, lang: &Lang) -> Result<Vec<Row>, String> {
    let texts = Texts::load(locales)?;
    if texts.manifest.language(lang).is_none() {
        return Err(format!("{lang} is not a language of this project"));
    }
    let is_source = lang == texts.source();
    let source = texts.messages(texts.source());
    let translated = if is_source { Vec::new() } else { texts.messages(lang) };
    let state = if is_source { State::default() } else { State::load(&locales.state_file(&lang.to_string())).unwrap_or_default() };
    let mut out = Vec::new();
    for (file, original) in &source {
        let table = std::path::Path::new(file).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let (text, state) = match is_source {
            true => (Some(one_line(original)), if original.is_placeholder() { RowState::Missing } else { RowState::Translated }),
            false => match translated.iter().find(|(_, message)| message.key == original.key) {
                None => (None, RowState::Missing),
                Some((_, message)) => {
                    let row_state = if state.standing(&original.key, &original.fingerprint, &message.fingerprint) == Standing::Stale {
                        RowState::Stale
                    } else if !original.key.starts_with('-') && message.fingerprint == original.fingerprint && message.letters().chars().any(char::is_alphabetic) && !message.same_on_purpose() && !original.same_on_purpose() {
                        RowState::Same
                    } else {
                        RowState::Translated
                    };
                    (Some(one_line(message)), row_state)
                }
            },
        };
        out.push(Row { key: original.key.clone(), table, source: one_line(original), text, state });
    }
    Ok(out)
}

/// The rows whose key, table or texts have every word of `query` (any case); with `open`,
/// only the missing and stale ones.
pub fn filter<'a>(rows: &'a [Row], query: &str, open: bool) -> Vec<&'a Row> {
    let query = query.trim().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    rows.iter()
        .filter(|row| !open || row.state.is_open())
        .filter(|row| {
            let all = format!("{} {} {} {}", row.key, row.table, row.source, row.text.as_deref().unwrap_or_default()).to_lowercase();
            words.iter().all(|word| all.contains(word))
        })
        .collect()
}

/// A message's value (else its first attribute) on one line.
fn one_line(message: &Message) -> String {
    let text = message.texts.first().or_else(|| message.attribute_texts.first().and_then(|(_, texts)| texts.first()));
    text.map(|text| text.replace('\u{FFFC}', "{…}").split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default()
}
