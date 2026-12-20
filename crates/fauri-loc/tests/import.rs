//! Import problems name their row and column; empty cells and dry runs.

mod common;

use fauri_loc::{Format, ImportOptions, Locales};

fn exported() -> (std::path::PathBuf, Locales, String) {
    let dir = common::fixture("texts");
    let locales = Locales::find(&dir).unwrap();
    let file = fauri_loc::export(&locales, Format::Csv, None, &[]).unwrap().remove(0);
    let text = std::fs::read_to_string(&file).unwrap();
    (file, locales, text)
}

fn ru(locales: &Locales) -> String {
    std::fs::read_to_string(locales.dir.join("ru/ui.ftl")).unwrap()
}

#[test]
fn problems_name_row_and_column_and_the_rest_is_imported() {
    let (file, locales, text) = exported();
    let broken = text
        .replace(",Quit,Выйти\r\n", ",Quit,Выйти {\r\n")
        .replace(",\"{ -game }, версия { $version }\"", ",\"{ -game }, версия { $count }\"")
        .replace(",—,Осталось { $n } модуля\r\n", ",—,\r\n")
        .replace(",Проведите вверх\r\n", ",Смахните вверх\r\n")
        + "ui,nope,,,X,Y\r\nother,menu-quit,,,Quit,Выход\r\nui,menu-play.nope,,,X,Y\r\n";
    std::fs::write(&file, broken).unwrap();
    let before = ru(&locales);
    let done = fauri_loc::import(&locales, &file, &ImportOptions::default()).unwrap();
    assert_eq!(done.problems, [
        "row 21, column F: there is no table \"other\" (locales.ron, `tables`)",
        "row 6, column F: $count is not a value of the source text of \"about\" ($version)",
        "row 8, column F: no [few] form of hud-left, which ru needs",
        "row 22, column F: \"menu-play\" has no part menu-play.nope",
        "row 4, column F: Expected an inline expression",
        "row 20, column F: \"nope\" is not in assets/locales/en/ui.ftl",
    ]);
    assert_eq!(done.changed, [("ru".to_owned(), "jump-hint".to_owned())]);
    assert_eq!(ru(&locales), before.replace("Проведите вверх", "Смахните вверх"));
}

#[test]
fn an_empty_cell_keeps_the_translation_unless_asked() {
    let (file, locales, text) = exported();
    std::fs::write(&file, text.replace(",Quit,Выйти\r\n", ",Quit,\r\n").replace(",Start a new game,Начать новую игру\r\n", ",Start a new game,\r\n")).unwrap();
    let before = ru(&locales);
    let kept = fauri_loc::import(&locales, &file, &ImportOptions::default()).unwrap();
    assert!(kept.changed.is_empty() && kept.problems.is_empty(), "{kept:?}");
    assert_eq!(ru(&locales), before);
    let dry = fauri_loc::import(&locales, &file, &ImportOptions { clear_empty: true, dry_run: true, ..Default::default() }).unwrap();
    assert_eq!(ru(&locales), before);
    let cleared = fauri_loc::import(&locales, &file, &ImportOptions { clear_empty: true, ..Default::default() }).unwrap();
    assert_eq!((dry.changed.clone(), dry.removed.clone()), (cleared.changed.clone(), cleared.removed.clone()));
    assert_eq!(cleared.removed, [("ru".to_owned(), "menu-quit".to_owned())]);
    assert_eq!(cleared.changed, [("ru".to_owned(), "menu-play".to_owned())]);
    assert_eq!(ru(&locales), before.replace("    .tooltip = Начать новую игру\n", "").replace("menu-quit = Выйти\n", ""));
}

#[test]
fn the_source_column_is_taken_only_when_asked() {
    let (file, locales, text) = exported();
    fauri_loc::refresh(&locales).unwrap();
    std::fs::write(&file, text.replace(",Quit,Выйти\r\n", ",Leave,Выйти\r\n")).unwrap();
    let en = || std::fs::read_to_string(locales.dir.join("en/ui.ftl")).unwrap();
    let before = en();
    assert!(fauri_loc::import(&locales, &file, &ImportOptions::default()).unwrap().changed.is_empty());
    assert_eq!(en(), before);
    let done = fauri_loc::import(&locales, &file, &ImportOptions { source: true, ..Default::default() }).unwrap();
    assert_eq!(done.changed, [("en".to_owned(), "menu-quit".to_owned())]);
    assert_eq!(en(), before.replace("menu-quit = Quit", "menu-quit = Leave"));
    assert!(fauri_loc::check(&locales).findings.iter().any(|finding| finding.code == "stale" && finding.key.as_deref() == Some("menu-quit")));
}
