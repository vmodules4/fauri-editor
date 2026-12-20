//! A table for translators in memory, the same for CSV and XLIFF: a row per text a
//! translator fills in (a message, an attribute, one form of a select), a cell per language.
//!
//! Row keys: `menu-play`, `menu-play.tooltip`, `hud-left [few]`, `hud-left.tip [touch]`,
//! `-game` (a term: a word other texts use).

use std::fmt;

use fauri_locale::Lang;

/// A cell of a form the language does not have (`[few]` in English): left alone on import.
pub const NO_FORM: &str = "—";

/// One row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// The table (`ui` of `<lang>/ui.ftl`).
    pub table: String,
    pub key: RowKey,
    /// For the translator: the comment above the message (its group's first), not read back.
    pub comment: String,
    /// `# max: N` of the source message.
    pub max: Option<usize>,
    /// A cell per language of the sheet, the source first.
    pub cells: Vec<String>,
    /// Per cell: the translation is stale (the source changed after it).
    pub stale: Vec<bool>,
    /// What the source says for this row: its cell, or for a form it lacks its default form.
    pub source_text: String,
    /// Where the row was read: the spreadsheet's row number, or the line of an XLIFF file.
    pub place: usize,
}

/// The languages of a sheet and its rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    /// The source first, then the translations, as the columns go.
    pub langs: Vec<Lang>,
    pub rows: Vec<Row>,
}

/// What a row is about.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct RowKey {
    /// `menu-play`, `-game`.
    pub id: String,
    pub attribute: Option<String>,
    /// The variant: `one`, `few`, `touch`, `0`.
    pub form: Option<String>,
}

impl RowKey {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (name, form) = match text.split_once(" [") {
            Some((name, form)) => (name, Some(form.strip_suffix(']')?.to_owned())),
            None => (text, None),
        };
        let (id, attribute) = match name.split_once('.') {
            Some((id, attribute)) => (id, Some(attribute.to_owned())),
            None => (name, None),
        };
        let valid = |name: &str| name.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        let ok = valid(id.strip_prefix('-').unwrap_or(id)) && attribute.as_deref().is_none_or(valid) && form.as_deref().is_none_or(|form| !form.is_empty() && !form.contains(' '));
        ok.then(|| Self { id: id.to_owned(), attribute, form })
    }

    /// The message's id and attribute, without the form: `hud-left.tip`.
    pub fn part(&self) -> String {
        match &self.attribute {
            Some(attribute) => format!("{}.{attribute}", self.id),
            None => self.id.clone(),
        }
    }
}

impl fmt::Display for RowKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.form {
            Some(form) => write!(f, "{} [{form}]", self.part()),
            None => write!(f, "{}", self.part()),
        }
    }
}

/// `A`, `B`, … `Z`, `AA`: a spreadsheet's name of the column with this 0-based index.
pub fn column(index: usize) -> String {
    let (mut index, mut name) = (index + 1, String::new());
    while index > 0 {
        name.insert(0, (b'A' + ((index - 1) % 26) as u8) as char);
        index = (index - 1) / 26;
    }
    name
}
