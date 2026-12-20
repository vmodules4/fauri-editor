//! Tables for translators: export, import, and the way back without loss.

mod common;

use std::path::{Path, PathBuf};

use fauri_loc::{Format, ImportOptions, Lang, Locales};

/// The nested select is written back the way Fluent's serializer lays it out.
fn normalised(text: &str) -> String {
    text.replace("    [female] { $count ->\n        [one] У неё один\n       *[other] У неё { $count }\n    }", "    [female]\n        { $count ->\n            [one] У неё один\n           *[other] У неё { $count }\n        }")
}

fn ru(dir: &Path) -> PathBuf {
    dir.join("assets/locales/ru/ui.ftl")
}

fn round_trip(format: Format) {
    let dir = common::fixture("texts");
    let locales = Locales::find(&dir).unwrap();
    let original = std::fs::read_to_string(ru(&dir)).unwrap();
    let files = fauri_loc::export(&locales, format, Some(&dir.join("out").join(if format == Format::Csv { "t.csv" } else { "t.xlf" })), &[]).unwrap();
    std::fs::write(ru(&dir), "").unwrap();
    let done = fauri_loc::import(&locales, &files[0], &ImportOptions::default()).unwrap();
    assert!(done.problems.is_empty(), "{:?}", done.problems);
    assert_eq!(done.changed.len(), 10);
    assert_eq!(std::fs::read_to_string(ru(&dir)).unwrap(), normalised(&original));
    // Recorded as made from the current source; nothing more to do a second time.
    let report = fauri_loc::check(&locales);
    assert!(!report.findings.iter().any(|finding| finding.code == "stale" || finding.code == "untranslated"), "{:?}", report.findings);
    let again = fauri_loc::import(&locales, &files[0], &ImportOptions::default()).unwrap();
    assert!(again.changed.is_empty() && again.files.is_empty(), "{again:?}");
}

#[test]
fn csv_goes_there_and_back() {
    round_trip(Format::Csv);
}

#[test]
fn xliff_goes_there_and_back() {
    round_trip(Format::Xliff);
}

#[test]
fn csv_rows_are_as_designed() {
    let dir = common::fixture("texts");
    let files = fauri_loc::export(&Locales::find(&dir).unwrap(), Format::Csv, None, &[]).unwrap();
    let text = std::fs::read_to_string(&files[0]).unwrap();
    assert!(text.starts_with("\u{feff}table,key,comment,max,en,ru\r\nui,menu-play,\"## Menu\nA button on the main screen.\",12,Play,Играть\r\n"));
    assert!(text.contains("\r\nui,hud-left [one],## Counts,,{ $n } module left,Остался { $n } модуль\r\nui,hud-left [few],,,—,Осталось { $n } модуля\r\nui,hud-left [many],,,—,Осталось { $n } модулей\r\nui,hud-left [other],,,{ $n } modules left,\r\n"));
    assert!(text.contains("\r\nui,place [two],,,{ $n }nd,—\r\n"));
    assert!(text.contains("\r\nui,jump-hint [keyboard],,,\"Press { KEY(\"\"jump\"\") }\",\"Нажмите { KEY(\"\"jump\"\") }\"\r\n"));
}

#[test]
fn one_edited_cell_changes_one_message() {
    let dir = common::fixture("texts");
    let locales = Locales::find(&dir).unwrap();
    // Written by hand: a comment, a blank line, text outside the select.
    let mine = std::fs::read_to_string(ru(&dir)).unwrap().replace("menu-quit = Выйти\n", "# Ours.\nmenu-quit = Выйти\n\n").replace("hud-left = { $n ->\n    [one] Остался", "hud-left = Осталось { $n ->\n    [one]").replace("    [few] Осталось", "    [few]").replace("   *[many] Осталось", "   *[many]");
    std::fs::write(ru(&dir), &mine).unwrap();
    let files = fauri_loc::export(&locales, Format::Csv, None, &[]).unwrap();
    let text = std::fs::read_to_string(&files[0]).unwrap();
    assert!(text.contains(",Осталось { $n } модуль\r\n"), "the text around a select goes into each form");
    std::fs::write(&files[0], text.replace(",Quit,Выйти\r\n", ",Quit,Выход\r\n")).unwrap();
    let done = fauri_loc::import(&locales, &files[0], &ImportOptions::default()).unwrap();
    assert_eq!(done.changed, [("ru".to_owned(), "menu-quit".to_owned())]);
    assert_eq!(std::fs::read_to_string(ru(&dir)).unwrap(), mine.replace("menu-quit = Выйти", "menu-quit = Выход"));
}

#[test]
fn plural_rows_follow_every_language_of_the_file() {
    let dir = common::scratch("plurals");
    std::fs::write(dir.join("project.ron"), "(name: \"P\")").unwrap();
    let locales = Locales::find(&dir).unwrap();
    fauri_loc::init(&locales, &Lang::parse("en").unwrap(), "English").unwrap();
    for (id, name) in [("ru", "Русский"), ("pl", "Polski"), ("ar", "العربية")] {
        fauri_loc::add(&locales, &Lang::parse(id).unwrap(), name).unwrap();
    }
    std::fs::write(dir.join("assets/locales/en/ui.ftl"), "n = { $n ->\n    [one] one\n   *[other] many\n}\n").unwrap();
    std::fs::write(dir.join("assets/locales/pl/ui.ftl"), "n = { $n ->\n    [one] jeden\n    [few] kilka\n    [many] wiele\n   *[other] ułamek\n}\n").unwrap();
    let files = fauri_loc::export(&locales, Format::Csv, None, &[]).unwrap();
    let text = std::fs::read_to_string(&files[0]).unwrap();
    let rows: Vec<&str> = text.lines().skip(1).map(|line| line.trim_end_matches('\r')).collect();
    assert_eq!(rows, [
        "ui,n [zero],,,—,—,—,",
        "ui,n [one],,,one,,jeden,",
        "ui,n [two],,,—,—,—,",
        "ui,n [few],,,—,,kilka,",
        "ui,n [many],,,—,,wiele,",
        "ui,n [other],,,many,,ułamek,",
    ]);
    // Filled in for Arabic, every form but `other`: the default is its last form given.
    let filled = text.replace("ui,n [zero],,,—,—,—,", "ui,n [zero],,,—,—,—,صفر").replace("ui,n [one],,,one,,jeden,", "ui,n [one],,,one,,jeden,واحد").replace("ui,n [two],,,—,—,—,", "ui,n [two],,,—,—,—,اثنان").replace("ui,n [few],,,—,,kilka,", "ui,n [few],,,—,,kilka,قليل").replace("ui,n [many],,,—,,wiele,", "ui,n [many],,,—,,wiele,كثير");
    std::fs::write(&files[0], filled).unwrap();
    let done = fauri_loc::import(&locales, &files[0], &ImportOptions { langs: vec![Lang::parse("ar").unwrap()], ..Default::default() }).unwrap();
    assert!(done.problems.is_empty(), "{:?}", done.problems);
    assert_eq!(std::fs::read_to_string(dir.join("assets/locales/ar/ui.ftl")).unwrap(), "n = { $n ->\n    [zero] صفر\n    [one] واحد\n    [two] اثنان\n    [few] قليل\n   *[many] كثير\n}\n");
}
