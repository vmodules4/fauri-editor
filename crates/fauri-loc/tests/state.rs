//! Stale translations through the state file, across edits of the source and translation.

mod common;

use fauri_locale::Lang;
use fauri_loc::Locales;

fn stale(locales: &Locales) -> Vec<String> {
    fauri_loc::check(locales).findings.iter().filter(|finding| finding.code == "stale").map(|finding| finding.key.clone().unwrap_or_default()).collect()
}

#[test]
fn a_source_change_makes_the_translation_stale_until_it_changes_or_is_confirmed() {
    let dir = common::fixture("plain");
    let locales = Locales::find(&dir).unwrap();
    let en = dir.join("assets/locales/en/menu.ftl");
    let ru = dir.join("assets/locales/ru/menu.ftl");
    assert_eq!(fauri_loc::refresh(&locales).unwrap(), ["assets/locales/ru/.state.ron"]);
    let state = std::fs::read_to_string(dir.join("assets/locales/ru/.state.ron")).unwrap();
    let lines: Vec<&str> = state.lines().filter(|line| line.starts_with("    \"")).collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("    \"menu-options\": (\"") && lines[1].starts_with("    \"menu-play\": (\""), "sorted, one a line: {state}");
    assert!(stale(&locales).is_empty());
    // A comment is no change of the text.
    let text = std::fs::read_to_string(&en).unwrap();
    std::fs::write(&en, text.replace("menu-play = Play", "# A button\nmenu-play = Play").replace("menu-options = Options", "menu-options = Settings")).unwrap();
    assert_eq!(stale(&locales), ["menu-options"]);
    // Refreshing keeps it stale; changing the translation makes it fresh.
    fauri_loc::refresh(&locales).unwrap();
    assert_eq!(stale(&locales), ["menu-options"]);
    std::fs::write(&ru, "menu-play = Играть\nmenu-options = Параметры\n").unwrap();
    assert!(stale(&locales).is_empty());
    fauri_loc::refresh(&locales).unwrap();
    // Stale again after another source change; confirmed without a change by `mark`.
    let text = std::fs::read_to_string(&en).unwrap();
    std::fs::write(&en, text.replace("menu-options = Settings", "menu-options = Game settings")).unwrap();
    assert_eq!(stale(&locales), ["menu-options"]);
    let ru_lang = Lang::parse("ru").unwrap();
    assert!(fauri_loc::mark(&locales, &ru_lang, &["no-such".to_owned()]).is_err());
    assert_eq!(fauri_loc::mark(&locales, &ru_lang, &["menu-options".to_owned()]).unwrap(), ["menu-options"]);
    assert!(stale(&locales).is_empty());
    let stats = fauri_loc::stats(&locales).unwrap();
    assert_eq!((stats[1].keys, stats[1].translated, stats[1].missing, stats[1].stale), (3, 2, 1, 0));
    assert_eq!(stats[1].words_left, 2);
}
