//! The rows of the hub's "Texts" screen (state, search, filter) and one entry saved from it.

mod common;

use fauri_loc::{Lang, Locales, RowState, entry_text, rows, save_entry};

fn lang(id: &str) -> Lang {
    Lang::parse(id).unwrap()
}

fn states(locales: &Locales, id: &str) -> Vec<(String, RowState)> {
    rows(locales, &lang(id)).unwrap().into_iter().map(|row| (row.key, row.state)).collect()
}

fn state_of(locales: &Locales, key: &str) -> RowState {
    states(locales, "ru").into_iter().find(|(found, _)| found == key).unwrap().1
}

#[test]
fn rows_tell_translated_missing_stale_and_same() {
    let dir = common::fixture("labels");
    let locales = Locales::find(&dir).unwrap();
    assert_eq!(state_of(&locales, "menu-play"), RowState::Translated);
    assert_eq!(state_of(&locales, "menu-quit"), RowState::Missing);
    fauri_loc::mark(&locales, &lang("ru"), &[]).unwrap();
    let menu = dir.join("assets/locales/en/menu.ftl");
    std::fs::write(&menu, std::fs::read_to_string(&menu).unwrap().replace("menu-play = Play", "menu-play = Play now")).unwrap();
    assert_eq!(state_of(&locales, "menu-play"), RowState::Stale);
    save_entry(&locales, &lang("ru"), "menu-quit", "menu-quit = Quit").unwrap();
    assert_eq!(state_of(&locales, "menu-quit"), RowState::Same);
    let source = rows(&locales, &lang("en")).unwrap();
    assert!(source.iter().all(|row| row.state == RowState::Translated && row.text.as_deref() == Some(row.source.as_str())));
}

#[test]
fn search_reads_key_table_and_texts_and_the_filter_keeps_open_work() {
    let dir = common::fixture("labels");
    let locales = Locales::find(&dir).unwrap();
    let all = rows(&locales, &lang("ru")).unwrap();
    let keys = |query: &str, open: bool| fauri_loc::rows::filter(&all, query, open).into_iter().map(|row| row.key.as_str()).collect::<Vec<_>>();
    assert_eq!(keys("hud", false), ["hud-left"]);
    assert_eq!(keys("ИГРАТЬ", false), ["menu-play"]);
    assert_eq!(keys("quit", false), ["menu-quit"]);
    assert_eq!(keys("", true), ["menu-quit"]);
    assert_eq!(keys("", false).len(), all.len());
}

#[test]
fn a_saved_translation_goes_to_its_file_keeps_comments_and_is_no_longer_stale() {
    let dir = common::fixture("labels");
    let locales = Locales::find(&dir).unwrap();
    let ru_menu = dir.join("assets/locales/ru/menu.ftl");
    std::fs::write(&ru_menu, format!("# Keep me.\n{}", std::fs::read_to_string(&ru_menu).unwrap())).unwrap();
    fauri_loc::mark(&locales, &lang("ru"), &[]).unwrap();
    let menu = dir.join("assets/locales/en/menu.ftl");
    std::fs::write(&menu, std::fs::read_to_string(&menu).unwrap().replace("menu-play = Play", "menu-play = Play now")).unwrap();
    assert_eq!(state_of(&locales, "menu-play"), RowState::Stale);
    let (file, text) = entry_text(&locales, &lang("ru"), "menu-play").unwrap().unwrap();
    assert_eq!((file.as_str(), text.as_str()), ("assets/locales/ru/menu.ftl", "menu-play = Играть\n    .tooltip = Начать новую игру"));
    let written = save_entry(&locales, &lang("ru"), "menu-play", "menu-play = Играть сейчас\n    .tooltip = Начать новую игру").unwrap();
    assert_eq!(written, "assets/locales/ru/menu.ftl");
    let after = std::fs::read_to_string(&ru_menu).unwrap();
    assert!(after.starts_with("# Keep me.\nmenu-play = Играть сейчас\n"), "{after}");
    assert_eq!(state_of(&locales, "menu-play"), RowState::Translated);
    // A key the language lacks goes to the table the source has it in.
    save_entry(&locales, &lang("ru"), "hud-left", "hud-left = { $n } осталось").unwrap();
    assert!(std::fs::read_to_string(dir.join("assets/locales/ru/hud.ftl")).unwrap().contains("{ $n } осталось"));
    save_entry(&locales, &lang("ru"), "menu-quit", "menu-quit = Выход").unwrap();
    assert!(after.len() < std::fs::read_to_string(&ru_menu).unwrap().len());
    assert_eq!(entry_text(&locales, &lang("ru"), "menu-quit").unwrap().unwrap().1, "menu-quit = Выход");
}

#[test]
fn a_broken_message_is_refused_and_nothing_is_written() {
    let dir = common::fixture("labels");
    let locales = Locales::find(&dir).unwrap();
    let ru_menu = dir.join("assets/locales/ru/menu.ftl");
    let before = std::fs::read_to_string(&ru_menu).unwrap();
    let refused = |entry: &str| save_entry(&locales, &lang("ru"), "menu-play", entry).unwrap_err().join(" ");
    assert!(refused("menu-play = Играть { $count }").contains("$count"));
    assert!(refused("menu-play = Играть {").contains("parse"));
    assert!(refused("menu-play = <b>Играть").contains("markup"));
    assert!(refused("menu-quit = Выход").contains("menu-play"));
    assert_eq!(std::fs::read_to_string(&ru_menu).unwrap(), before);
}
