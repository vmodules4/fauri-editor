//! The application's name per language, its iOS files and the Android manifest warning.

mod common;

use std::path::Path;

use fauri_loc::{Locales, ios};

fn put(dir: &Path, file: &str, text: &str) {
    fauri_loc::write(&dir.join(file), text).unwrap();
}

/// A game with en (source), ru, pt-BR (falls back to pt), pt, de (no key), sr-Latn and a
/// pseudo-language.
fn game() -> std::path::PathBuf {
    let dir = common::scratch("app-name");
    put(&dir, "project.ron", "(name: \"g\", android: [(name: \"phone\", manifest: \"android/AndroidManifest.xml\")])\n");
    let langs = ["en", "ru", "pt-BR", "pt", "de", "sr-Latn", "qps-ploc"].map(|id| format!("(id: \"{id}\", name: \"{id}\")")).join(", ");
    put(&dir, "assets/locales/locales.ron", &format!("(source: \"en\", languages: [{langs}], tables: [\"ui\"])\n"));
    put(&dir, "assets/locales/en/ui.ftl", "app-name = Rock & Roll's \"Run\"\nmenu-play = Play\n");
    put(&dir, "assets/locales/ru/ui.ftl", "app-name = Бег\n");
    put(&dir, "assets/locales/pt/ui.ftl", "app-name = Corrida\n");
    put(&dir, "assets/locales/pt-BR/ui.ftl", "menu-play = Jogar\n");
    put(&dir, "assets/locales/de/ui.ftl", "app-name = { $n } Lauf\n");
    put(&dir, "assets/locales/sr-Latn/ui.ftl", "app-name = Trka\n");
    dir
}

#[test]
fn names_resolve_with_fallbacks() {
    let dir = game();
    let names = fauri_loc::app_names(&Locales::find(&dir).unwrap()).unwrap().unwrap();
    let got: Vec<(String, String)> = names.names.iter().map(|name| (name.lang.to_string(), name.name.clone())).collect();
    let source = "Rock & Roll's \"Run\"".to_owned();
    let want = [("en", source.as_str()), ("ru", "Бег"), ("pt-BR", "Corrida"), ("pt", "Corrida"), ("de", source.as_str()), ("sr-Latn", "Trka")];
    assert_eq!(got, want.map(|(lang, name)| (lang.to_owned(), name.to_owned())));
}

#[test]
fn nothing_without_the_key_or_texts() {
    let dir = game();
    put(&dir, "assets/locales/en/ui.ftl", "menu-play = Play\n");
    assert!(fauri_loc::app_names(&Locales::find(&dir).unwrap()).unwrap().is_none());
    let empty = common::scratch("app-name-none");
    assert!(fauri_loc::app_names(&Locales::find(&empty).unwrap()).unwrap().is_none());
}

#[test]
fn ios_files_are_escaped() {
    let dir = game();
    let names = fauri_loc::app_names(&Locales::find(&dir).unwrap()).unwrap().unwrap();
    assert_eq!(ios::info_plist_strings("A \"b\" \\ c\nd"), "\"CFBundleDisplayName\" = \"A \\\"b\\\" \\\\ c\\nd\";\n\"CFBundleName\" = \"A \\\"b\\\" \\\\ c\\nd\";\n");
    assert_eq!(ios::localizations(&names), ["en", "ru", "pt-BR", "pt", "de", "sr-Latn"]);
    let out = dir.join("ios");
    let written = ios::write_ios(&names, &out).unwrap();
    assert_eq!(written.len(), 7);
    let ru = std::fs::read_to_string(out.join("ru.lproj/InfoPlist.strings")).unwrap();
    assert_eq!(ru, "\"CFBundleDisplayName\" = \"Бег\";\n\"CFBundleName\" = \"Бег\";\n");
    let part = std::fs::read_to_string(out.join("Info.plist.part")).unwrap();
    assert!(part.starts_with("<key>CFBundleDevelopmentRegion</key>\n<string>en</string>\n") && part.contains("\t<string>sr-Latn</string>\n</array>\n"), "{part}");
}

#[test]
fn manifest_without_locale_changes_is_warned() {
    let dir = game();
    let manifest = "<manifest>\n    <application>\n        <activity android:name=\"android.app.NativeActivity\"\n            android:configChanges=\"orientation|keyboardHidden|locale\">\n";
    put(&dir, "android/AndroidManifest.xml", manifest);
    let report = fauri_loc::check(&Locales::find(&dir).unwrap());
    let found: Vec<_> = report.findings.iter().filter(|finding| finding.code == "android-config-changes").collect();
    assert_eq!(found.len(), 1, "{:?}", report.findings);
    assert_eq!((found[0].file.as_str(), found[0].line), ("android/AndroidManifest.xml", 3));
    assert!(found[0].text.contains("layoutDirection") && !found[0].text.contains("locale and"), "{}", found[0].text);
    put(&dir, "android/AndroidManifest.xml", &manifest.replace("|locale\"", "|locale|layoutDirection\""));
    let report = fauri_loc::check(&Locales::find(&dir).unwrap());
    assert!(!report.findings.iter().any(|finding| finding.code == "android-config-changes"));
}
