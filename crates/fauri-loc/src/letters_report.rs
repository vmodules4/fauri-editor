//! `fauri loc fonts`: the letters each language uses, and which a role's fonts lack.

use std::collections::BTreeSet;

use fauri_locale::Lang;
use fauri_locale::tools::number_chars;
use serde::Serialize;

use crate::Locales;
use crate::fonts::{self, BODY, Fonts};
use crate::tables::Texts;
use crate::usage::Usage;

/// The letters of one language.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LangLetters {
    pub lang: Lang,
    /// Every letter its texts and numbers need, sorted.
    pub letters: String,
    pub roles: Vec<RoleLetters>,
}

/// A role's fonts against the letters it draws.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RoleLetters {
    pub role: String,
    /// The fonts looked in, in order.
    pub fonts: Vec<String>,
    /// Scenes show some keys with this role (`body`: always): `letters` are theirs. Otherwise
    /// all the language's letters, as if every text could use it.
    pub known: bool,
    pub letters: String,
    pub missing: String,
    /// Letters the fonts lack that only the capitals of `letters` have (`TextCase::Upper`).
    pub missing_capitals: String,
}

pub fn letters(locales: &Locales) -> Result<Vec<LangLetters>, String> {
    let texts = Texts::load(locales)?;
    let usage = Usage::scan(locales, Some(&texts));
    let fonts = Fonts::load(locales, &texts.manifest);
    let mut out = Vec::new();
    for entry in &texts.manifest.languages {
        let lang = &entry.id;
        let messages = texts.messages(lang);
        let numbers = number_chars(lang);
        let of = |filter: &dyn Fn(&str) -> bool| -> String {
            let mut set = BTreeSet::new();
            for (_, message) in messages.iter().filter(|(_, message)| filter(&message.key)) {
                set.extend(message.letters().chars());
                if !message.variables.is_empty() {
                    set.extend(numbers.chars());
                }
            }
            set.into_iter().filter(|c| !fonts::needs_no_glyph(*c)).collect()
        };
        let all = of(&|_| true);
        let mut roles = Vec::new();
        for role in fonts::roles(&texts.manifest) {
            let known = role == BODY || usage.scenes.roles.iter().any(|(_, found)| *found == role);
            let letters = match role == BODY || !known {
                true => all.clone(),
                false => of(&|key| usage.role(key) == Some(role.as_str())),
            };
            let chain = fonts::chain(&texts.manifest, &role, lang);
            let missing = fonts::missing(&fonts, &chain, &letters).into_iter().collect();
            let missing_capitals = fonts::missing(&fonts, &chain, &fonts::capitals_only(lang, &letters)).into_iter().collect();
            roles.push(RoleLetters { role, fonts: chain, known, letters, missing, missing_capitals });
        }
        out.push(LangLetters { lang: lang.clone(), letters: all, roles });
    }
    Ok(out)
}
