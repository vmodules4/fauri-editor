//! `fauri loc check`: every check of the project's texts, read-only.

use fauri_locale::tools::{self, Finding, Severity};
use serde::Serialize;

use crate::disk::{self, Disk};
use crate::state::{Standing, State};
use crate::tables::Texts;
use crate::usage::Usage;
use crate::{Locales, letters};

/// What a check found, errors first.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Report {
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn errors(&self) -> usize {
        self.findings.iter().filter(|finding| finding.severity == Severity::Error).count()
    }

    pub fn warnings(&self) -> usize {
        self.findings.len() - self.errors()
    }
}

/// Every check: the tables (the engine's checks), stale translations, `locales.ron` against
/// the files, keys of code and scenes, labels without a key, letters without a font.
pub fn check(locales: &Locales) -> Report {
    let texts = match Texts::load(locales) {
        Ok(texts) => texts,
        Err(error) => return Report { findings: vec![Finding::error("manifest", &locales.show(&locales.manifest_file()), 0, error)] },
    };
    let usage = Usage::scan(locales, Some(&texts));
    let mut findings = tools::check(texts.source(), &texts.tables, &usage.code.functions);
    findings.extend(disk::check(locales, &texts.manifest, &Disk::scan(&locales.dir)));
    findings.extend(stale(locales, &texts));
    findings.extend(keys(&texts, &usage));
    findings.extend(values(&texts, &usage));
    for label in &usage.scenes.unkeyed {
        let why = match label.empty_key {
            true => "an empty key: the code's text replaces it",
            false => "no `Localized`: no language changes it",
        };
        let text = format!("{}: a label with its own text {:?} and {why} (give it a key, or mark it `// {}`)", label.entity, label.text, crate::bsn_text::RAW);
        findings.push(Finding::warning("label-unkeyed", &label.file, label.line, text));
    }
    findings.extend(letters::check(locales, &texts, &usage));
    findings.extend(crate::android_manifest::check(locales));
    tools::sort(&mut findings);
    Report { findings }
}

/// Translations made from an older source text, by the state files.
fn stale(locales: &Locales, texts: &Texts) -> Vec<Finding> {
    let mut findings = Vec::new();
    for lang in texts.translations() {
        let path = locales.state_file(&lang.to_string());
        let state = match State::load(&path) {
            Ok(state) => state,
            Err(error) => {
                findings.push(Finding::error("state", &locales.show(&path), 0, format!("{error}: fix the line or delete the file (stale translations are then forgotten)")).lang(&lang));
                continue;
            }
        };
        let messages = texts.messages(&lang);
        for (key, source, translation) in texts.pairs(&lang) {
            if state.standing(&key, &source, &translation) == Standing::Stale
                && let Some((file, message)) = messages.iter().find(|(_, message)| message.key == key)
            {
                findings.push(Finding::warning("stale", file, message.line, format!("\"{key}\" was translated from an older source text: update it, or confirm it with `fauri loc mark {lang} --key {key}`")).key(&key).lang(&lang));
            }
        }
    }
    findings
}

/// Keys used in code or scenes that the source language does not have.
fn keys(texts: &Texts, usage: &Usage) -> Vec<Finding> {
    let source = texts.messages(texts.source());
    let mut findings: Vec<Finding> = Vec::new();
    for found in usage.uses() {
        let (base, attribute) = found.key.split_once('.').map_or((found.key.as_str(), None), |(base, attribute)| (base, Some(attribute)));
        let term = format!("-{base}");
        let message = source.iter().map(|(_, message)| message).find(|message| message.key == base || (attribute.is_none() && message.key == term));
        let known = message.is_some_and(|message| attribute.is_none_or(|attribute| message.attributes.iter().any(|name| name == attribute)));
        if !known && !findings.iter().any(|old| old.file == found.file && old.line == found.line && old.key.as_deref() == Some(&found.key)) {
            findings.push(Finding::error("unknown-key", &found.file, found.line, format!("\"{}\" is in no table of {} (`fauri loc extract` adds it)", found.key, texts.source())).key(&found.key));
        }
    }
    findings
}

/// Values a source message uses that no `loc!` of its key in code passes (nor `.set`,
/// `.with`, a global). Quiet for a key only scenes or a `loc-used:` marker use.
fn values(texts: &Texts, usage: &Usage) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (file, message) in texts.messages(texts.source()) {
        let uses: Vec<_> = usage.code.uses.iter().filter(|found| found.key.split('.').next() == Some(message.key.as_str())).collect();
        if uses.is_empty() || message.key.starts_with('-') {
            continue;
        }
        let passed = |name: &String| uses.iter().any(|found| found.values.contains(name)) || usage.code.set.contains(name) || crate::code::GLOBALS.contains(&name.as_str());
        let unset: Vec<String> = message.variables.iter().filter(|name| !passed(name)).map(|name| format!("${name}")).collect();
        if !unset.is_empty() {
            let first = &uses[0];
            findings.push(Finding::warning("value-unset", &file, message.line, format!("\"{}\" uses {}, which no loc!(\"{}\", …) in the code passes (first at {}:{}), nor `.set`", message.key, unset.join(", "), message.key, first.file, first.line)).key(&message.key));
        }
    }
    findings
}
