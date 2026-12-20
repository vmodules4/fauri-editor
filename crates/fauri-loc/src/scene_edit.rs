//! One entity's key changed in a `.bsn` file's text, the rest of the file kept as it is: the
//! key of its `Localized` replaced, or a `Localized` put right after its `Label3d`. For files
//! written by hand (Jackdaw's or the author's); a file the converter writes from a `.blend`
//! is changed in Blender instead.

use crate::bsn_text::entities;

/// The type path scenes spell `Localized` with.
pub const LOCALIZED: &str = "fauri_locale_core::localized::Localized";

/// `text` with the key of the entity at `path` (names below the file's root) set to `key`.
pub fn set_key(text: &str, path: &[String], key: &str) -> Result<String, String> {
    let file = entities(text);
    let shown = path.join("/");
    let mut found = file.entities.iter().filter(|entity| entity.path == path);
    let entity = found.next().ok_or_else(|| format!("no entity {shown:?} in the file"))?;
    if found.next().is_some() {
        return Err(format!("more than one entity is called {shown:?}: rename one, or change the file by hand"));
    }
    let literal = quote(key);
    match (&entity.key, &entity.label) {
        (Some(found), _) => match &found.literal {
            Some(span) => Ok(format!("{}{literal}{}", &text[..span.start], &text[span.end..])),
            // A bare `Localized` (or one without `key`): written whole.
            None => {
                let indent = &found.indent;
                Ok(format!("{}{LOCALIZED} {{\n{indent}    key: {literal},\n{indent}}}{}", &text[..found.whole.start], &text[found.whole.end..]))
            }
        },
        (None, Some(label)) => {
            let indent = &label.indent;
            let block = format!("\n{indent}{LOCALIZED} {{\n{indent}    key: {literal},\n{indent}}}");
            Ok(format!("{}{block}{}", &text[..label.end], &text[label.end..]))
        }
        (None, None) => Err(format!("{shown:?} has no `Label3d` in this file")),
    }
}

/// A string literal as `.bsn` spells it.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::set_key;

    const SCENE: &str = "#Menu\nbevy_ecs::hierarchy::Children [\n    #Title\n    fauri_ui_core::text::Label3d {\n        size: 0.1,\n    }\n    fauri_locale_core::localized::Localized {\n        key: \"menu-title\",\n    }\n    ,\n    #Play\n    fauri_ui_core::text::Label3d {\n        text: \"PLAY\",\n    }\n    // a comment kept\n    ,\n    #Twin\n    fauri_ui_core::text::Label3d\n    ,\n    #Twin\n    fauri_ui_core::text::Label3d\n]\n";

    fn path(names: &str) -> Vec<String> {
        names.split('/').map(str::to_owned).collect()
    }

    #[test]
    fn a_key_is_replaced_in_place() {
        let changed = set_key(SCENE, &path("Title"), "menu-name").unwrap();
        assert_eq!(changed, SCENE.replace("\"menu-title\"", "\"menu-name\""));
    }

    #[test]
    fn a_label_without_a_key_gets_one_after_it() {
        let changed = set_key(SCENE, &path("Play"), "menu-play").unwrap();
        let expected = SCENE.replace("        text: \"PLAY\",\n    }\n", "        text: \"PLAY\",\n    }\n    fauri_locale_core::localized::Localized {\n        key: \"menu-play\",\n    }\n");
        assert_eq!(changed, expected);
        // Read back: the key is there, the file's other entities as they were.
        assert_eq!(set_key(&changed, &path("Play"), "x").unwrap(), expected.replace("\"menu-play\"", "\"x\""));
        assert_eq!(super::super::scenes::scan("a.bsn", &changed).uses.len(), 2);
    }

    #[test]
    fn a_bare_localized_gets_its_key_written_whole() {
        let scene = "#A\nbevy_ecs::hierarchy::Children [\n    #Score\n    fauri_locale_core::localized::Localized\n    fauri_ui_core::text::Label3d {\n        text: \"Score\",\n    }\n]\n";
        let changed = set_key(scene, &path("Score"), "hud-score").unwrap();
        assert_eq!(changed, scene.replace("    fauri_locale_core::localized::Localized\n", "    fauri_locale_core::localized::Localized {\n        key: \"hud-score\",\n    }\n"));
        let scanned = super::super::scenes::scan("a.bsn", scene);
        assert!(scanned.uses.is_empty() && scanned.unkeyed.len() == 1 && scanned.unkeyed[0].empty_key, "a bare Localized is an empty key: {scanned:?}");
    }

    #[test]
    fn what_cannot_be_found_is_said() {
        assert!(set_key(SCENE, &path("Gone"), "a").unwrap_err().contains("no entity"));
        assert!(set_key(SCENE, &path("Twin"), "a").unwrap_err().contains("more than one"));
        assert!(set_key("#A\nbevy_transform::components::transform::Transform\n", &[], "a").unwrap_err().contains("no `Label3d`"));
    }
}
