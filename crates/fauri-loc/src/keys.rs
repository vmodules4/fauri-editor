//! The keys of a game's tables, for a picker (the editor's key field): each key with its table,
//! its text in the source language and the languages that have it; a search over them; and a
//! new key written into a table of the source language.

use fauri_locale::Lang;
use fauri_locale::tools::{self, Message};

use crate::tables::Texts;
use crate::{Locales, write};

/// One key a `Localized` can name: a message, or one of its attributes (`menu-play.tooltip`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEntry {
    pub key: String,
    /// The table it is in (`menu` of `en/menu.ftl`).
    pub table: String,
    /// Its text in the source language, on one line; a value shows as `{…}`.
    pub text: String,
    /// The languages that have it (not counting fallbacks).
    pub langs: Vec<Lang>,
}

/// How a key stands in a language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyState {
    /// No key: the game's code sets the text.
    Empty,
    /// The source language does not have it.
    Unknown,
    /// The language does not have it: the source language's text shows.
    Missing,
    Present,
}

/// Every key of the tables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyIndex {
    pub source: Option<Lang>,
    /// The languages of `locales.ron`, in its order.
    pub langs: Vec<Lang>,
    pub tables: Vec<String>,
    /// By key.
    pub entries: Vec<KeyEntry>,
}

impl KeyIndex {
    pub fn load(locales: &Locales) -> Result<Self, String> {
        Ok(Self::of(&Texts::load(locales)?))
    }

    pub fn of(texts: &Texts) -> Self {
        let source = texts.source().clone();
        let langs: Vec<Lang> = texts.manifest.languages.iter().map(|entry| entry.id.clone()).collect();
        let by_lang: Vec<(Lang, Vec<(String, Message)>)> = langs.iter().map(|lang| (lang.clone(), texts.messages(lang))).collect();
        let has = |key: &str, attribute: Option<&str>| -> Vec<Lang> {
            let found = |messages: &Vec<(String, Message)>| messages.iter().any(|(_, message)| message.key == key && attribute.is_none_or(|name| message.attributes.iter().any(|known| known == name)));
            by_lang.iter().filter(|(_, messages)| found(messages)).map(|(lang, _)| lang.clone()).collect()
        };
        let mut entries = Vec::new();
        for (file, message) in by_lang.iter().find(|(lang, _)| *lang == source).map(|(_, messages)| messages.as_slice()).unwrap_or_default() {
            if message.key.starts_with('-') {
                continue;
            }
            let table = std::path::Path::new(file).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            if message.has_value {
                entries.push(KeyEntry { key: message.key.clone(), table: table.clone(), text: one_line(message.texts.first()), langs: has(&message.key, None) });
            }
            for (name, texts) in &message.attribute_texts {
                entries.push(KeyEntry { key: format!("{}.{name}", message.key), table: table.clone(), text: one_line(texts.first()), langs: has(&message.key, Some(name)) });
            }
        }
        entries.sort_by(|one, other| one.key.cmp(&other.key));
        Self { source: Some(source), langs, tables: texts.manifest.tables.clone(), entries }
    }

    pub fn get(&self, key: &str) -> Option<&KeyEntry> {
        self.entries.iter().find(|entry| entry.key == key)
    }

    /// How `key` stands in `lang`; a pseudo-language has what the source has.
    pub fn state(&self, key: &str, lang: &Lang) -> KeyState {
        if key.is_empty() {
            return KeyState::Empty;
        }
        match self.get(key) {
            None => KeyState::Unknown,
            Some(entry) if lang.is_pseudo() || entry.langs.contains(lang) => KeyState::Present,
            Some(_) => KeyState::Missing,
        }
    }

    /// The keys whose key, text or table has every word of `query` (any case): the key itself
    /// first, then keys starting with it, then the rest, each by key. At most `limit`.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&KeyEntry> {
        let query = query.trim().to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut found: Vec<(u8, &KeyEntry)> = self
            .entries
            .iter()
            .filter(|entry| {
                let all = format!("{} {} {}", entry.key, entry.table, entry.text).to_lowercase();
                words.iter().all(|word| all.contains(word))
            })
            .map(|entry| (if entry.key == query { 0 } else if entry.key.starts_with(&query) { 1 } else if entry.key.contains(&query) { 2 } else { 3 }, entry))
            .collect();
        found.sort_by(|one, other| one.0.cmp(&other.0).then(one.1.key.cmp(&other.1.key)));
        found.into_iter().take(limit).map(|(_, entry)| entry).collect()
    }

    /// The table a new key goes to, as `fauri loc extract` chooses it: the one with most keys
    /// of the same first word (`menu-` of `menu-play`), else the table of that name, else the
    /// first.
    pub fn table_for(&self, key: &str) -> Option<String> {
        let word = key.split('-').next().unwrap_or(key);
        let count = |table: &String| self.entries.iter().filter(|entry| entry.table == *table && entry.key.split('-').next() == Some(word)).count();
        let best = self.tables.iter().map(|table| (count(table), table)).filter(|(count, _)| *count > 0).max_by_key(|(count, _)| *count).map(|(_, table)| table.clone());
        best.or_else(|| self.tables.iter().find(|table| *table == word).cloned()).or_else(|| self.tables.first().cloned())
    }
}

fn one_line(text: Option<&String>) -> String {
    text.map(|text| text.replace('\u{FFFC}', "{…}").split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default()
}

/// Whether `key` can be a message's key: a letter, then letters, digits, `-` and `_`.
pub fn valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Adds `key = text` (plain text: braces are shown as they are) at the end of the source
/// language's `table`; the file it changed, as findings name files. An empty text is written
/// as `TODO`, which the checks call unwritten.
pub fn add_key(locales: &Locales, table: &str, key: &str, text: &str) -> Result<String, String> {
    if !valid_key(key) {
        return Err(format!("{key:?} cannot be a key: a Latin letter, then letters, digits, - and _"));
    }
    let texts = Texts::load(locales)?;
    if !texts.manifest.tables.iter().any(|known| known == table) {
        return Err(format!("locales.ron lists no table {table:?}"));
    }
    if texts.messages(texts.source()).iter().any(|(_, message)| message.key == key) {
        return Err(format!("{key:?} is a key already"));
    }
    let path = locales.table_file(&texts.source().to_string(), table);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let text = text.trim();
    let entry = tools::plain_entry(key, &[tools::Piece::Text(if text.is_empty() { tools::PLACEHOLDER } else { text })])?;
    write(&path, &tools::set_entry(&old, &entry)?)?;
    Ok(locales.show(&path))
}
