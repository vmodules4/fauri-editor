//! `locales/<lang>/.state.ron`: for each translated key, the fingerprints of the source text
//! and of the translation when the two were last seen to match.
//!
//! A translation is stale when the source text changed since and the translation did not.
//! When the translation changed too (a translator worked on it), it is taken as made from
//! the current source. The file is written by `fauri loc check`, `extract`, `add`, `mark` and
//! `import` (an imported translation is made from the current source)
//! (never by the session or `fauri check`): fresh entries are brought up to date, stale ones
//! stay stale until the translation changes or `fauri loc mark` confirms it. One key a line,
//! sorted, so two branches merge line by line; a wrong line after a merge only makes one
//! translation show as stale or fresh once.

use std::collections::BTreeMap;
use std::path::Path;

/// The file name inside a language folder.
pub const FILE: &str = ".state.ron";

/// Key -> (fingerprint of the source text, fingerprint of the translation).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State(pub BTreeMap<String, (String, String)>);

/// How a translation stands against the source text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Made from the current source text, as far as the state knows.
    Fresh,
    /// The source text changed after the translation was made.
    Stale,
}

impl State {
    /// An absent file is an empty state; a broken one is an error.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => ron::from_str(&text).map(Self).map_err(|error| format!("line {}: {}", error.span.start.line, error.code)),
            Err(_) => Ok(Self::default()),
        }
    }

    pub fn standing(&self, key: &str, source: &str, translation: &str) -> Standing {
        match self.0.get(key) {
            Some((was_source, was_translation)) if was_source != source && was_translation == translation => Standing::Stale,
            _ => Standing::Fresh,
        }
    }

    /// Fresh translations recorded as they are now; stale ones kept; keys no longer
    /// translated dropped. `current`: key, source fingerprint, translation fingerprint.
    pub fn refreshed(&self, current: &[(String, String, String)]) -> Self {
        let mut next = BTreeMap::new();
        for (key, source, translation) in current {
            let entry = match (self.standing(key, source, translation), self.0.get(key)) {
                (Standing::Stale, Some(old)) => old.clone(),
                _ => (source.clone(), translation.clone()),
            };
            next.insert(key.clone(), entry);
        }
        Self(next)
    }

    /// These keys confirmed as made from the current source text.
    pub fn confirm(&mut self, current: &[(String, String, String)], keys: &[String]) {
        for (key, source, translation) in current.iter().filter(|(key, ..)| keys.contains(key)) {
            self.0.insert(key.clone(), (source.clone(), translation.clone()));
        }
    }

    pub fn text(&self) -> String {
        let mut out = String::from("// The source text each translation was made from (fingerprints: source, translation).\n// Written by `fauri loc`; keep it in git. See `fauri loc mark` for a stale translation that is still right.\n{\n");
        for (key, (source, translation)) in &self.0 {
            out.push_str(&format!("    {key:?}: ({source:?}, {translation:?}),\n"));
        }
        out.push_str("}\n");
        out
    }

    /// Writes the file when its text changes; whether it did.
    pub fn save(&self, path: &Path) -> Result<bool, String> {
        let text = self.text();
        if std::fs::read_to_string(path).is_ok_and(|old| old.replace("\r\n", "\n") == text) {
            return Ok(false);
        }
        crate::project::write(path, &text)?;
        Ok(true)
    }
}
