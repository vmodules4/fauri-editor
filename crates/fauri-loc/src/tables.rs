//! The tables the game loads: the listed ones of the listed languages, read from disk.

use fauri_locale::tools::{Message, Read, Table, read};
use fauri_locale::{Lang, Manifest};

use crate::Locales;

/// `locales.ron` (its text and what it says) and the tables it lists that exist.
#[derive(Clone, Debug)]
pub struct Texts {
    pub manifest_text: String,
    pub manifest: Manifest,
    pub tables: Vec<Table>,
}

impl Texts {
    pub fn load(locales: &Locales) -> Result<Self, String> {
        let (manifest_text, manifest) = locales.manifest()?;
        let mut tables = Vec::new();
        for entry in &manifest.languages {
            for name in &manifest.tables {
                let path = locales.table_file(&entry.id.to_string(), name);
                if let Ok(text) = std::fs::read_to_string(&path) {
                    tables.push(Table { lang: entry.id.clone(), file: locales.show(&path), text });
                }
            }
        }
        Ok(Self { manifest_text, manifest, tables })
    }

    pub fn source(&self) -> &Lang {
        &self.manifest.source
    }

    /// The tables of a language, each read: file and messages.
    pub fn read(&self, lang: &Lang) -> Vec<(&str, Read)> {
        self.tables.iter().filter(|table| table.lang == *lang).map(|table| (table.file.as_str(), read(&table.text))).collect()
    }

    /// The messages of a language by key, the first definition of a key winning.
    pub fn messages(&self, lang: &Lang) -> Vec<(String, Message)> {
        let mut out: Vec<(String, Message)> = Vec::new();
        for (file, read) in self.read(lang) {
            for message in read.messages {
                if !out.iter().any(|(_, known)| known.key == message.key) {
                    out.push((file.to_owned(), message));
                }
            }
        }
        out
    }

    /// The translations: every listed language but the source.
    pub fn translations(&self) -> Vec<Lang> {
        self.manifest.languages.iter().map(|entry| entry.id.clone()).filter(|lang| lang != self.source()).collect()
    }
}

impl Texts {
    /// Keys a language and the source both have: key, source fingerprint, translation
    /// fingerprint (what the state file keeps).
    pub fn pairs(&self, lang: &Lang) -> Vec<(String, String, String)> {
        let source = self.messages(self.source());
        let translated = self.messages(lang);
        source.iter().filter_map(|(_, original)| {
            let (_, message) = translated.iter().find(|(_, message)| message.key == original.key)?;
            Some((original.key.clone(), original.fingerprint.clone(), message.fingerprint.clone()))
        }).collect()
    }
}
