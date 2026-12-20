//! The application's name for iOS: `<lang>.lproj/InfoPlist.strings` per language and the
//! `CFBundleLocalizations` list. The iOS build itself is not here; this writes the files it
//! (or a person) copies into the application bundle.

use std::path::Path;

use crate::app_name::AppNames;

/// A text as a `.strings` file quotes it.
pub fn strings_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(letter),
        }
    }
    out
}

/// The text of one language's `InfoPlist.strings`.
pub fn info_plist_strings(name: &str) -> String {
    let name = strings_escape(name);
    format!("\"CFBundleDisplayName\" = \"{name}\";\n\"CFBundleName\" = \"{name}\";\n")
}

/// The `.lproj` folder of a language: Apple takes BCP 47 ids (`ru`, `pt-BR`, `zh-Hans`).
pub fn lproj(lang: &str) -> String {
    format!("{lang}.lproj")
}

/// The `CFBundleLocalizations` list: every language, the source first.
pub fn localizations(names: &AppNames) -> Vec<String> {
    names.names.iter().map(|name| name.lang.to_string()).collect()
}

/// The Info.plist lines to add: the development region and the list of languages.
pub fn info_plist_part(names: &AppNames) -> String {
    let langs: String = localizations(names).iter().map(|lang| format!("\t<string>{lang}</string>\n")).collect();
    format!("<key>CFBundleDevelopmentRegion</key>\n<string>{}</string>\n<key>CFBundleLocalizations</key>\n<array>\n{langs}</array>\n", names.source().lang)
}

/// Writes `<lang>.lproj/InfoPlist.strings` per language and `Info.plist.part` into `dir`;
/// the files written.
pub fn write_ios(names: &AppNames, dir: &Path) -> Result<Vec<String>, String> {
    let mut written = Vec::new();
    for name in &names.names {
        let file = dir.join(lproj(&name.lang.to_string())).join("InfoPlist.strings");
        crate::write(&file, &info_plist_strings(&name.name))?;
        written.push(file.display().to_string());
    }
    let part = dir.join("Info.plist.part");
    crate::write(&part, &info_plist_part(names))?;
    written.push(part.display().to_string());
    Ok(written)
}
