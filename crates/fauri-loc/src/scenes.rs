//! Keys scenes use: `Localized { key: "…" }` on an entity of a `.bsn` file, and labels with
//! a text of their own and no key (`Label3d { text: "PLAY" }` without `Localized`, or with an
//! empty key), which no language changes - unless marked as raw on purpose (`// loc-raw`, see
//! [`crate::bsn_text`]). A label's `font` tells the role its key's letters are drawn with.

use crate::bsn_text::entities;
use crate::code::Use;

/// A label with a text and no key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unkeyed {
    pub file: String,
    pub line: usize,
    pub text: String,
    /// The entity's path of names (`Main Page/Play`).
    pub entity: String,
    /// It has a `Localized` with an empty key (the code fills it): its own text is replaced.
    pub empty_key: bool,
}

/// What one scene file says about texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scene {
    pub uses: Vec<Use>,
    pub unkeyed: Vec<Unkeyed>,
    /// Key -> font role of the label it is on, when the label names one.
    pub roles: Vec<(String, String)>,
}

/// Reads a `.bsn` file.
pub fn scan(file: &str, text: &str) -> Scene {
    let mut scene = Scene::default();
    let found = entities(text);
    for entity in &found.entities {
        let unkeyed = |empty_key| {
            let label = entity.label.as_ref()?;
            let has_letters = label.text.chars().any(char::is_alphabetic);
            (has_letters && !found.is_raw(entity)).then(|| Unkeyed { file: file.to_owned(), line: label.line, text: label.text.clone(), entity: entity.shown(), empty_key })
        };
        match &entity.key {
            // An empty key: a label the game's code fills (`Localized::default()`); no key is used.
            Some(key) if key.key.is_empty() => scene.unkeyed.extend(unkeyed(true)),
            Some(key) => {
                if let Some(label) = entity.label.as_ref().filter(|label| !label.font.is_empty()) {
                    scene.roles.push((key.key.clone(), label.font.clone()));
                }
                scene.uses.push(Use { key: key.key.clone(), values: Vec::new(), file: file.to_owned(), line: key.line });
            }
            None => scene.unkeyed.extend(unkeyed(false)),
        }
    }
    scene.uses.sort_by_key(|found| found.line);
    scene.unkeyed.sort_by_key(|found| found.line);
    scene
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_empty_key_uses_no_key_and_its_own_text_is_reported() {
        let text = "[\n    fauri_ui_core::text::Label3d { size: 0.1 }\n    fauri_locale_core::localized::Localized { key: \"\" }\n    ,\n    #Play\n    fauri_ui_core::text::Label3d { text: \"PLAY\" }\n    ,\n    #Filled\n    fauri_ui_core::text::Label3d { text: \"Score\" }\n    fauri_locale_core::localized::Localized { key: \"\" }\n]\n";
        let scene = super::scan("a.bsn", text);
        assert!(scene.uses.is_empty(), "no key is used: {:?}", scene.uses);
        let found: Vec<(&str, bool)> = scene.unkeyed.iter().map(|label| (label.entity.as_str(), label.empty_key)).collect();
        assert_eq!(found, [("Play", false), ("Filled", true)]);
    }

    #[test]
    fn labels_marked_raw_are_not_reported() {
        let text = "// loc-raw: Menu/Version\n#Root\nbevy_ecs::hierarchy::Children [\n    #Logo\n    // loc-raw\n    fauri_ui_core::text::Label3d { text: \"ACME\" }\n    ,\n    #Menu\n    bevy_ecs::hierarchy::Children [\n        #Version\n        fauri_ui_core::text::Label3d { text: \"v1.2 beta\" }\n        ,\n        #\"Play Now\"\n        fauri_ui_core::text::Label3d { text: \"Play\", font: \"title\" }\n    ]\n]\n";
        let scene = super::scan("a.bsn", text);
        let found: Vec<(&str, usize)> = scene.unkeyed.iter().map(|label| (label.entity.as_str(), label.line)).collect();
        assert_eq!(found, [("Menu/Play Now", 14)]);
        let whole = super::scan("a.bsn", &format!("// loc-raw: *\n{text}"));
        assert!(whole.unkeyed.is_empty());
    }

    #[test]
    fn a_bare_label_has_no_text_and_keys_keep_their_role() {
        let text = "#A\nfauri_ui_core::text::Label3d\nbevy_ecs::hierarchy::Children [\n    fauri_ui_core::text::Label3d { font: \"title\" }\n    fauri_locale_core::localized::Localized {\n        key: \"menu-title\",\n    }\n]\n";
        let scene = super::scan("a.bsn", text);
        assert!(scene.unkeyed.is_empty());
        assert_eq!(scene.roles, [("menu-title".to_owned(), "title".to_owned())]);
        assert_eq!(scene.uses[0].line, 5);
    }
}
