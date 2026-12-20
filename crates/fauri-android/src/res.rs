//! The application's name per language as Android resources: `res/values/strings.xml` (the
//! source language) and `res/values-<qualifier>/strings.xml` per language, each with
//! `app_name`, and the manifest's label pointing at it.

use std::path::Path;

/// The resource folder suffix of a language id: `ru` → `ru`, `pt-BR` → `pt-rBR`, ids with a
/// script or a numeric region → `b+sr+Latn`, `b+es+419` (the BCP 47 form).
pub fn qualifier(lang: &str) -> Result<String, String> {
    let parts: Vec<&str> = lang.split(['-', '_']).filter(|part| !part.is_empty()).collect();
    let bad = || format!("{lang}: not a language id Android knows");
    let (language, rest) = parts.split_first().ok_or_else(bad)?;
    if !(2..=3).contains(&language.len()) || !language.chars().all(|letter| letter.is_ascii_alphabetic()) {
        return Err(bad());
    }
    let language = language.to_ascii_lowercase();
    match rest {
        [] => Ok(language),
        [region] if region.len() == 2 && region.chars().all(|letter| letter.is_ascii_alphabetic()) => Ok(format!("{language}-r{}", region.to_ascii_uppercase())),
        _ => Ok(std::iter::once(language).chain(rest.iter().map(|part| part.to_string())).fold("b".to_owned(), |all, part| format!("{all}+{part}"))),
    }
}

/// A text as an Android string resource holds it: XML escaped, and `'`, `"`, `@`, `?` and
/// `\` escaped the way aapt2 reads them.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (index, letter) in text.chars().enumerate() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\'' => out.push_str("\\'"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '@' | '?' if index == 0 => {
                out.push('\\');
                out.push(letter);
            }
            _ => out.push(letter),
        }
    }
    out
}

/// One `strings.xml` with `app_name`.
pub fn strings_xml(name: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <string name=\"app_name\">{}</string>\n</resources>\n", escape(name))
}

/// Writes `res/` under `dir` for (language id, name) pairs, the source language first; the
/// folders written.
pub fn write(dir: &Path, names: &[(String, String)]) -> Result<Vec<String>, String> {
    let Some((_, source)) = names.first() else { return Ok(Vec::new()) };
    let mut folders = vec![("values".to_owned(), source.clone())];
    for (lang, name) in names {
        folders.push((format!("values-{}", qualifier(lang)?), name.clone()));
    }
    let mut written = Vec::new();
    for (folder, name) in folders {
        let path = dir.join(&folder);
        std::fs::create_dir_all(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        std::fs::write(path.join("strings.xml"), strings_xml(&name)).map_err(|error| format!("{}: {error}", path.display()))?;
        written.push(folder);
    }
    Ok(written)
}

/// The manifest with every `android:label` of `<application>` and `<activity>` set to
/// `@string/app_name`; `<application>` gets one when it has none.
pub fn label(text: &str) -> String {
    const LABEL: &str = "android:label=\"";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut application_labelled = false;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let end = rest[start..].find('>').map_or(rest.len(), |at| start + at + 1);
        let mut tag = rest[start..end].to_owned();
        let named = |name: &str| tag.starts_with(name) && tag[name.len()..].starts_with(|letter: char| letter.is_whitespace() || letter == '>' || letter == '/');
        let (application, activity) = (named("<application"), named("<activity"));
        if application || activity {
            if let Some(at) = tag.find(LABEL) {
                let value = at + LABEL.len();
                let close = tag[value..].find('"').map_or(tag.len(), |offset| value + offset);
                tag.replace_range(value..close, "@string/app_name");
                application_labelled |= application;
            } else if application && !application_labelled {
                tag.insert_str("<application".len(), " android:label=\"@string/app_name\"");
                application_labelled = true;
            }
        }
        out.push_str(&tag);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}
