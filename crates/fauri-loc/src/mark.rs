//! Writing the state files: brought up to date after work on the texts, or a stale
//! translation confirmed as still right (`fauri loc mark`).

use fauri_locale::Lang;

use crate::Locales;
use crate::state::State;
use crate::tables::Texts;

/// Every translation's state brought up to date (stale ones stay stale); the files written.
pub fn refresh(locales: &Locales) -> Result<Vec<String>, String> {
    let texts = Texts::load(locales)?;
    let mut written = Vec::new();
    for lang in texts.translations() {
        let path = locales.state_file(&lang.to_string());
        if !path.parent().is_some_and(|folder| folder.is_dir()) {
            continue;
        }
        let state = State::load(&path).map_err(|error| format!("{}: {error}", locales.show(&path)))?;
        if state.refreshed(&texts.pairs(&lang)).save(&path)? {
            written.push(locales.show(&path));
        }
    }
    Ok(written)
}

/// The translations of `keys` (all of the language's when empty) confirmed as made from the
/// current source text; the keys confirmed.
pub fn mark(locales: &Locales, lang: &Lang, keys: &[String]) -> Result<Vec<String>, String> {
    let texts = Texts::load(locales)?;
    if lang == texts.source() || texts.manifest.language(lang).is_none() {
        return Err(format!("{lang} is not a translation of this project"));
    }
    let path = locales.state_file(&lang.to_string());
    let pairs = texts.pairs(lang);
    let unknown: Vec<&String> = keys.iter().filter(|key| !pairs.iter().any(|(found, ..)| found == *key)).collect();
    if !unknown.is_empty() {
        return Err(format!("{lang} has no translation of {}", unknown.iter().map(|key| format!("\"{key}\"")).collect::<Vec<_>>().join(", ")));
    }
    let keys: Vec<String> = if keys.is_empty() { pairs.iter().map(|(key, ..)| key.clone()).collect() } else { keys.to_vec() };
    let mut state = State::load(&path).map_err(|error| format!("{}: {error}", locales.show(&path)))?.refreshed(&pairs);
    state.confirm(&pairs, &keys);
    state.save(&path)?;
    Ok(keys)
}
