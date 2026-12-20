//! The application's name per language (`app-name` in the tables): what the Android build
//! writes as `res/values-<qualifier>/strings.xml` and iOS as `<lang>.lproj/InfoPlist.strings`.

use fauri_locale::Lang;
use fauri_locale::tools::Message;

use crate::Locales;
use crate::tables::Texts;

/// The key of the application's name: a plain message, no values.
pub const APP_NAME: &str = "app-name";

/// One language's application name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppName {
    pub lang: Lang,
    pub name: String,
}

/// The names of a game: the source language first, then every other listed language but
/// the pseudo-languages, in `locales.ron`'s order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppNames {
    pub names: Vec<AppName>,
}

impl AppNames {
    pub fn source(&self) -> &AppName {
        &self.names[0]
    }
}

/// The text of a plain message: a value, no attributes, no variables, references or selects.
fn plain(message: &Message) -> Option<String> {
    let simple = message.has_value && message.variables.is_empty() && message.functions.is_empty() && message.references.is_empty() && message.selects.is_empty();
    match (simple, message.texts.as_slice()) {
        (true, [text]) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        _ => None,
    }
}

fn find(texts: &Texts, lang: &Lang) -> Option<String> {
    texts.messages(lang).into_iter().find(|(_, message)| message.key == APP_NAME).and_then(|(_, message)| plain(&message))
}

/// The application's name in every language of the game. `Ok(None)` when the game has no
/// `locales.ron` or its source language has no `app-name`: nothing to do then. A language
/// without the key (or with one that is not plain text) takes its fallback's, then the
/// source text.
pub fn app_names(locales: &Locales) -> Result<Option<AppNames>, String> {
    if !locales.exists() {
        return Ok(None);
    }
    let texts = Texts::load(locales)?;
    let source = texts.source().clone();
    let Some(original) = find(&texts, &source) else {
        return Ok(None);
    };
    let mut names = vec![AppName { lang: source.clone(), name: original.clone() }];
    for lang in texts.translations().into_iter().filter(|lang| !lang.is_pseudo()) {
        let name = lang.fallbacks().iter().find_map(|step| find(&texts, step)).unwrap_or_else(|| original.clone());
        names.push(AppName { lang, name });
    }
    Ok(Some(AppNames { names }))
}
