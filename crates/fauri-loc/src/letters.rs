//! Letters the texts of a language need that its fonts do not draw.

use std::collections::BTreeMap;

use fauri_locale::tools::{Finding, number_chars};

use crate::fonts::{self, BODY, Fonts};
use crate::tables::Texts;
use crate::usage::Usage;
use crate::Locales;

/// Per language and table: an error for a letter no font draws (a key a scene shows with a
/// role: no font of that role), a warning for one only a role other than `body` draws.
pub fn check(locales: &Locales, texts: &Texts, usage: &Usage) -> Vec<Finding> {
    let manifest_file = locales.show(&locales.manifest_file());
    let fonts = Fonts::load(locales, &texts.manifest);
    let mut findings: Vec<Finding> = fonts.broken().into_iter().map(|why| Finding::error("font", &manifest_file, 0, why)).collect();
    let roles = fonts::roles(&texts.manifest);
    for entry in &texts.manifest.languages {
        let lang = &entry.id;
        let chains: Vec<(String, Vec<String>)> = roles.iter().map(|role| (role.clone(), fonts::chain(&texts.manifest, role, lang))).collect();
        let body = chains.iter().find(|(role, _)| role == BODY).map(|(_, chain)| chain.clone()).unwrap_or_default();
        if body.is_empty() {
            findings.push(Finding::warning("no-fonts", &manifest_file, 0, format!("{lang}: no font of role \"body\" is known, letters are not checked: name the fonts built into code in `built_in`")).lang(lang));
            continue;
        }
        let any: Vec<String> = chains.iter().flat_map(|(_, chain)| chain.clone()).collect();
        let mut missing: BTreeMap<&str, BTreeMap<char, (usize, String)>> = BTreeMap::new();
        let mut gaps: BTreeMap<&str, BTreeMap<char, (usize, String)>> = BTreeMap::new();
        let mut capitals: BTreeMap<&str, BTreeMap<char, (usize, String)>> = BTreeMap::new();
        let messages = texts.messages(lang);
        let numbers = number_chars(lang);
        // A capital written somewhere in the language is checked as a letter already.
        let written: String = messages.iter().map(|(_, message)| message.letters()).collect();
        for (file, message) in &messages {
            let mut text = message.letters();
            if !message.variables.is_empty() {
                text.push_str(&numbers);
            }
            let role_chain = usage.role(&message.key).and_then(|role| chains.iter().find(|(name, _)| name == role)).map(|(_, chain)| chain);
            let place = (message.line, message.key.clone());
            for letter in fonts::missing(&fonts, role_chain.unwrap_or(&any), &text) {
                missing.entry(file).or_default().entry(letter).or_insert_with(|| place.clone());
            }
            for letter in fonts::missing(&fonts, role_chain.unwrap_or(&any), &fonts::capitals_only(lang, &text).chars().filter(|c| !written.contains(*c)).collect::<String>()) {
                capitals.entry(file).or_default().entry(letter).or_insert_with(|| place.clone());
            }
            if role_chain.is_none() {
                for letter in fonts::missing(&fonts, &body, &text) {
                    if !missing.get(file.as_str()).is_some_and(|found| found.contains_key(&letter)) {
                        gaps.entry(file).or_default().entry(letter).or_insert_with(|| place.clone());
                    }
                }
            }
        }
        for (file, letters) in missing {
            let (line, key) = letters.values().min().cloned().unwrap_or_default();
            let list: Vec<char> = letters.keys().copied().collect();
            findings.push(Finding::error("missing-letter", file, line, format!("{lang}: no font draws {} (first in \"{key}\"); it shows as '?'", fonts::shown(&list))).lang(lang));
        }
        for (file, letters) in capitals {
            let (line, key) = letters.values().min().cloned().unwrap_or_default();
            let list: Vec<char> = letters.keys().copied().collect();
            findings.push(Finding::warning("missing-capital", file, line, format!("{lang}: in capitals (`TextCase::Upper`, `UPPER()`) no font draws {} (first in \"{key}\")", fonts::shown(&list))).lang(lang));
        }
        for (file, letters) in gaps {
            let (line, key) = letters.values().min().cloned().unwrap_or_default();
            let list: Vec<char> = letters.keys().copied().collect();
            findings.push(Finding::warning("font-gap", file, line, format!("{lang}: only a role other than \"body\" draws {} (first in \"{key}\"): a body text with it shows '?'", fonts::shown(&list))).lang(lang));
        }
    }
    findings
}
