//! The keys of a game's tables for the editor's picker, a new key from it, a key set in a
//! scene's text, and the check of labels left with their own text.

mod common;

use fauri_loc::{KeyIndex, KeyState, Lang, Locales};

fn lang(id: &str) -> Lang {
    Lang::parse(id).unwrap()
}

#[test]
fn the_index_lists_keys_with_table_text_and_languages() {
    let dir = common::fixture("labels");
    let index = KeyIndex::load(&Locales::find(&dir).unwrap()).unwrap();
    let keys: Vec<(&str, &str, &str)> = index.entries.iter().map(|entry| (entry.key.as_str(), entry.table.as_str(), entry.text.as_str())).collect();
    // Terms are no keys; attributes are; a value shows as {…}.
    assert_eq!(keys, [("hud-left", "hud", "{…} modules left"), ("menu-play", "menu", "Play"), ("menu-play.tooltip", "menu", "Start a new game"), ("menu-quit", "menu", "Quit"), ("menu-title", "menu", "{…}")]);
    assert_eq!(index.state("menu-play", &lang("ru")), KeyState::Present);
    assert_eq!(index.state("menu-quit", &lang("ru")), KeyState::Missing);
    assert_eq!(index.state("menu-quit", &Lang::pseudo_accents()), KeyState::Present);
    assert_eq!(index.state("menu-gone", &lang("en")), KeyState::Unknown);
    assert_eq!(index.state("", &lang("ru")), KeyState::Empty);
}

#[test]
fn a_search_puts_the_key_first_and_reads_texts_too() {
    let dir = common::fixture("labels");
    let index = KeyIndex::load(&Locales::find(&dir).unwrap()).unwrap();
    let keys = |query: &str| index.search(query, 10).into_iter().map(|entry| entry.key.as_str()).collect::<Vec<_>>();
    assert_eq!(keys("menu-play"), ["menu-play", "menu-play.tooltip"]);
    assert_eq!(keys("PLAY"), ["menu-play", "menu-play.tooltip"]);
    assert_eq!(keys("new game"), ["menu-play.tooltip"]);
    assert_eq!(keys("hud"), ["hud-left"]);
    assert_eq!(keys(""), ["hud-left", "menu-play", "menu-play.tooltip", "menu-quit", "menu-title"]);
    assert_eq!(index.search("", 2).len(), 2);
    assert_eq!(index.table_for("menu-options").as_deref(), Some("menu"));
    assert_eq!(index.table_for("hud-score").as_deref(), Some("hud"));
    assert_eq!(index.table_for("other").as_deref(), Some("menu"));
}

#[test]
fn a_new_key_goes_to_the_source_table() {
    let dir = common::fixture("labels");
    let locales = Locales::find(&dir).unwrap();
    assert_eq!(fauri_loc::add_key(&locales, "menu", "menu-options", "Options {beta}").unwrap(), "assets/locales/en/menu.ftl");
    let text = std::fs::read_to_string(dir.join("assets/locales/en/menu.ftl")).unwrap();
    assert!(text.ends_with("menu-title = { -game }\nmenu-options = Options { \"{\" }beta{ \"}\" }\n"), "{text}");
    let index = KeyIndex::load(&locales).unwrap();
    assert_eq!(index.get("menu-options").unwrap().text, "Options {beta}");
    assert_eq!(index.state("menu-options", &lang("ru")), KeyState::Missing);
    assert!(fauri_loc::add_key(&locales, "menu", "menu-play", "x").unwrap_err().contains("already"));
    assert!(fauri_loc::add_key(&locales, "nope", "menu-new", "x").unwrap_err().contains("no table"));
    assert!(fauri_loc::add_key(&locales, "menu", "9 lives", "x").unwrap_err().contains("cannot be a key"));
    fauri_loc::add_key(&locales, "hud", "hud-empty", "").unwrap();
    assert!(std::fs::read_to_string(dir.join("assets/locales/en/hud.ftl")).unwrap().ends_with("hud-empty = TODO\n"));
}

#[test]
fn labels_with_their_own_text_are_warned_about_unless_marked_raw() {
    let dir = common::fixture("labels");
    let report = fauri_loc::check(&Locales::find(&dir).unwrap());
    let labels: Vec<String> = report.findings.iter().filter(|finding| finding.code == "label-unkeyed").map(|finding| format!("{}:{} {}", finding.file, finding.line, finding.text)).collect();
    assert_eq!(labels, [
        "assets/scenes/menu.bsn:26 Panel/Quit: a label with its own text \"QUIT\" and no `Localized`: no language changes it (give it a key, or mark it `// loc-raw`)",
        "assets/scenes/menu.bsn:31 Panel/Score: a label with its own text \"Score\" and an empty key: the code's text replaces it (give it a key, or mark it `// loc-raw`)",
    ]);
}

#[test]
fn a_game_without_texts_gets_no_label_warnings() {
    let dir = common::scratch("raw-game");
    std::fs::create_dir_all(dir.join("assets/scenes")).unwrap();
    std::fs::write(dir.join("project.ron"), "(name: \"Raw\", assets: \"assets\")\n").unwrap();
    std::fs::write(dir.join("assets/scenes/a.bsn"), "#A\nfauri_ui_core::text::Label3d {\n    text: \"PLAY\",\n}\n").unwrap();
    let locales = Locales::find(&dir).unwrap();
    assert!(!locales.exists(), "the session and `fauri check` skip a game without locales.ron");
    let report = fauri_loc::check(&locales);
    assert!(report.findings.iter().all(|finding| finding.code != "label-unkeyed"), "{:?}", report.findings);
}

#[test]
fn a_key_set_in_a_scene_reads_back() {
    let dir = common::fixture("labels");
    let file = dir.join("assets/scenes/menu.bsn");
    let text = std::fs::read_to_string(&file).unwrap();
    let path = |names: &str| names.split('/').map(str::to_owned).collect::<Vec<_>>();
    let text = fauri_loc::scene_edit::set_key(&text, &path("Panel/Quit"), "menu-quit").unwrap();
    let text = fauri_loc::scene_edit::set_key(&text, &path("Play"), "menu-title").unwrap();
    std::fs::write(&file, &text).unwrap();
    let scene = fauri_loc::scenes::scan("menu.bsn", &text);
    let keys: Vec<&str> = scene.uses.iter().map(|found| found.key.as_str()).collect();
    assert_eq!(keys, ["menu-title", "menu-quit"]);
    assert_eq!(scene.unkeyed.len(), 1, "only Score is left: {:?}", scene.unkeyed);
}
