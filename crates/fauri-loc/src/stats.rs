//! `fauri loc stats`: how far each language is.

use fauri_locale::Lang;
use serde::Serialize;

use crate::Locales;
use crate::state::{Standing, State};
use crate::tables::Texts;

/// One language's progress, in keys of the source language (messages and terms).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LangStats {
    pub lang: Lang,
    pub name: String,
    pub keys: usize,
    /// Present and made from the current source text (the source's own: written, not a
    /// placeholder).
    pub translated: usize,
    pub missing: usize,
    pub stale: usize,
    /// Words of the source texts that are missing or stale here.
    pub words_left: usize,
}

pub fn stats(locales: &Locales) -> Result<Vec<LangStats>, String> {
    let texts = Texts::load(locales)?;
    let source = texts.messages(texts.source());
    let mut out = Vec::new();
    for entry in &texts.manifest.languages {
        let lang = &entry.id;
        let mut row = LangStats { lang: lang.clone(), name: entry.name.clone(), keys: source.len(), translated: 0, missing: 0, stale: 0, words_left: 0 };
        if lang == texts.source() {
            let placeholders: Vec<_> = source.iter().filter(|(_, message)| message.is_placeholder()).collect();
            (row.missing, row.translated) = (placeholders.len(), source.len() - placeholders.len());
            out.push(row);
            continue;
        }
        let state = State::load(&locales.state_file(&lang.to_string())).unwrap_or_default();
        let translated = texts.messages(lang);
        for (_, original) in &source {
            match translated.iter().find(|(_, message)| message.key == original.key) {
                None => {
                    row.missing += 1;
                    row.words_left += original.words;
                }
                Some((_, message)) if state.standing(&original.key, &original.fingerprint, &message.fingerprint) == Standing::Stale => {
                    row.stale += 1;
                    row.words_left += original.words;
                }
                Some(_) => row.translated += 1,
            }
        }
        out.push(row);
    }
    Ok(out)
}
