//! Fonts against the letters of each language: tiny fonts made in the test.

mod common;

use fauri_loc::Locales;

#[test]
fn letters_per_language_and_role_and_what_fonts_lack() {
    let dir = common::fixture("plain");
    common::no_engine_font(&dir);
    common::put_font(&dir, "fonts/body.ttf", &common::latin());
    common::put_font(&dir, "fonts/cyrillic.ttf", "ИгалртьНсойк");
    let manifest = dir.join("assets/locales/locales.ron");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, text.replace("    tables: [", "    fonts: {\"title\": [(file: \"fonts/cyrillic.ttf\", only: [\"ru\"])]},\n    built_in: {\"body\": [\"fonts/body.ttf\"]},\n    tables: [")).unwrap();
    let locales = Locales::find(&dir).unwrap();
    let letters = fauri_loc::letters(&locales).unwrap();
    let ru = &letters[1];
    assert_eq!(ru.letters, "ИНагийкорсть");
    // A cut font needs the other case too (labels in capitals) and the number signs.
    assert_eq!(ru.case_forms, "АГЙКОРСТЬн");
    assert!(ru.numbers.contains("0123456789") && ru.numbers.contains(','), "{}", ru.numbers);
    assert_eq!(ru.full().chars().count(), 12 + 10 + ru.numbers.chars().count());
    let roles: Vec<(&str, &str, bool)> = ru.roles.iter().map(|role| (role.role.as_str(), role.missing.as_str(), role.known)).collect();
    // `title` falls back to `body`; no scene shows a title, so all letters count for it.
    assert_eq!(roles, [("body", "ИНагийкорсть", true), ("title", "и", false)]);
    assert_eq!(roles.len(), 2);
    let report = fauri_loc::check(&locales);
    let fonts: Vec<String> = report.findings.iter().filter(|finding| finding.code.contains("letter") || finding.code.contains("font")).map(|finding| finding.text.clone()).collect();
    assert_eq!(fonts, [
        "ru: no font draws 'и' (U+0438) (first in \"menu-options\"); it shows as '?'",
        "ru: only a role other than \"body\" draws 'И' (U+0418), 'Н' (U+041D), 'а' (U+0430), 'г' (U+0433), 'й' (U+0439), 'к' (U+043A), 'о' (U+043E), 'р' (U+0440), 'с' (U+0441), 'т' (U+0442), 'ь' (U+044C) (first in \"menu-play\"): a body text with it shows '?'",
    ]);
}

#[test]
fn a_missing_font_file_is_an_error() {
    let dir = common::fixture("plain");
    let manifest = dir.join("assets/locales/locales.ron");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, text.replace("    tables: [", "    built_in: {\"body\": [\"fonts/none.ttf\"]},\n    tables: [")).unwrap();
    let report = fauri_loc::check(&Locales::find(&dir).unwrap());
    assert!(report.findings.iter().any(|finding| finding.code == "font" && finding.text == "assets/fonts/none.ttf not found"));
}

#[test]
fn a_letter_missing_only_in_capitals_is_a_warning() {
    let dir = common::fixture("plain");
    common::no_engine_font(&dir);
    common::put_font(&dir, "fonts/body.ttf", &format!("{}ığş", common::latin()));
    let manifest = dir.join("assets/locales/locales.ron");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let text = text.replace("    tables: [", "    built_in: {\"body\": [\"fonts/body.ttf\"]},\n    tables: [").replace("// a comment kept", "\n        (id: \"tr\", name: \"Türkçe\"),");
    std::fs::write(&manifest, text).unwrap();
    std::fs::create_dir_all(dir.join("assets/locales/tr")).unwrap();
    std::fs::write(dir.join("assets/locales/tr/menu.ftl"), "menu-play = Oyna\nmenu-options = Ayarları değiştir\n").unwrap();
    std::fs::write(dir.join("assets/locales/tr/old.ftl"), "").unwrap();
    let locales = Locales::find(&dir).unwrap();
    let report = fauri_loc::check(&locales);
    let capitals: Vec<&str> = report.findings.iter().filter(|finding| finding.code == "missing-capital" && finding.lang.as_ref().is_some_and(|lang| lang.to_string() == "tr")).map(|finding| finding.text.as_str()).collect();
    assert_eq!(capitals, ["tr: in capitals (`TextCase::Upper`, `UPPER()`) no font draws 'Ğ' (U+011E), 'İ' (U+0130), 'Ş' (U+015E) (first in \"menu-options\")"]);
    let tr = fauri_loc::letters(&locales).unwrap().into_iter().find(|lang| lang.lang.to_string() == "tr").unwrap();
    assert_eq!(tr.roles[0].missing_capitals, "ĞİŞ");
    assert!(tr.case_forms.contains('İ') && tr.full().contains('İ'), "{}", tr.case_forms);
}

#[test]
fn the_engine_font_draws_what_the_game_fonts_lack() {
    let dir = common::fixture("plain");
    common::put_font(&dir, "fonts/body.ttf", &common::latin());
    let manifest = dir.join("assets/locales/locales.ron");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, text.replace("    tables: [", "    built_in: {\"body\": [\"fonts/body.ttf\"]},\n    tables: [")).unwrap();
    let locales = Locales::find(&dir).unwrap();
    let ru = fauri_loc::letters(&locales).unwrap().into_iter().find(|lang| lang.lang.to_string() == "ru").unwrap();
    assert_eq!((ru.roles[0].missing.as_str(), ru.roles[0].fonts.last().map(String::as_str)), ("", Some(fauri_loc::fonts::NOTO_REGULAR)));
    common::no_engine_font(&dir);
    let ru = fauri_loc::letters(&Locales::find(&dir).unwrap()).unwrap().into_iter().find(|lang| lang.lang.to_string() == "ru").unwrap();
    assert!(ru.roles[0].missing.contains('и'), "{}", ru.roles[0].missing);
}
