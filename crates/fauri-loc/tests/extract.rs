//! `extract` on Rust and scene files: keys found, missing ones added, unused listed, the
//! lists of `locales.ron` fixed, and nothing more on a second run.

mod common;

use fauri_loc::Locales;

#[test]
fn extract_adds_lists_and_fixes_then_rests() {
    let dir = common::fixture("plain");
    let locales = Locales::find(&dir).unwrap();
    let done = fauri_loc::extract(&locales, false).unwrap();
    assert_eq!(done.found, 4);
    let added: Vec<(&str, &str)> = done.added.iter().map(|(key, file)| (key.as_str(), file.as_str())).collect();
    assert_eq!(added, [("menu-play.tooltip", "assets/locales/en/menu.ftl"), ("hud-left", "assets/locales/en/hud.ftl"), ("menu-quit", "assets/locales/en/menu.ftl"), ("title-name", "assets/locales/en/menu.ftl")]);
    let unused: Vec<&str> = done.unused.iter().map(|(key, ..)| key.as_str()).collect();
    assert_eq!(unused, ["menu-options", "hud-health"]);
    assert_eq!(done.dynamic, [("src/menu.rs".to_owned(), 8)]);
    let read = |path: &str| std::fs::read_to_string(dir.join("assets/locales").join(path)).unwrap();
    assert_eq!(read("en/menu.ftl"), "### The main menu.\n\n# max: 12\nmenu-play = Play\n    .tooltip = TODO\nmenu-options = Options\nachievement-first = First steps\nmenu-quit = TODO\ntitle-name = TODO\n");
    assert_eq!(read("en/hud.ftl"), "# The head-up display.\nhud-health = Health\nhud-left = TODO { $modules } { $health }\n");
    // `old` is in no folder: unlisted; `hud` is on disk: listed; ru gets an empty hud.ftl.
    assert_eq!(read("locales.ron"), "(\n    source: \"en\",\n    // The menu's order.\n    languages: [\n        (id: \"en\", name: \"English\"),\n        (id: \"ru\", name: \"Русский\", assets: [\"ui/logo.png\"]), // a comment kept\n    ],\n    tables: [\n        \"menu\",\n        \"hud\",\n    ],\n)\n");
    assert_eq!(read("ru/hud.ftl"), "");
    // The new placeholders are reported until written; nothing else is wrong but fonts.
    let report = fauri_loc::check(&locales);
    let codes: Vec<&str> = report.findings.iter().map(|finding| finding.code).filter(|code| *code != "no-fonts").collect();
    assert!(codes.iter().all(|code| ["placeholder", "untranslated"].contains(code)), "{codes:?}");
    assert_eq!(report.errors(), 0);
    let before = common::snapshot(&dir);
    let again = fauri_loc::extract(&locales, false).unwrap();
    assert!(again.added.is_empty() && again.changes.is_empty(), "{again:?}");
    assert_eq!(common::snapshot(&dir), before);
}

#[test]
fn unused_keys_go_only_when_asked() {
    let dir = common::fixture("plain");
    let locales = Locales::find(&dir).unwrap();
    let done = fauri_loc::extract(&locales, true).unwrap();
    assert_eq!(done.removed, ["menu-options", "hud-health"]);
    let ru = std::fs::read_to_string(dir.join("assets/locales/ru/menu.ftl")).unwrap();
    assert_eq!(ru, "menu-play = Играть\n");
}

#[test]
fn a_dry_run_says_the_same_and_changes_nothing() {
    let dir = common::fixture("plain");
    let locales = Locales::find(&dir).unwrap();
    let before = common::snapshot(&dir);
    let dry = fauri_loc::extract_dry(&locales, true).unwrap();
    assert_eq!(common::snapshot(&dir), before);
    let real = fauri_loc::extract(&locales, true).unwrap();
    assert_eq!(dry, real);
    assert!(dry.changes.iter().any(|change| change.starts_with("assets/locales/ru/hud.ftl")), "{:?}", dry.changes);
}
