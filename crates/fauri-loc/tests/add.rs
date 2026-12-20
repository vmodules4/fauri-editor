//! `init` and `add`: localization started, a language added, the author's file kept.

mod common;

use fauri_locale::Lang;
use fauri_loc::Locales;

fn lang(id: &str) -> Lang {
    Lang::parse(id).unwrap()
}

#[test]
fn init_then_add_make_a_clean_project() {
    let dir = common::scratch("init");
    std::fs::write(dir.join("project.ron"), "(name: \"New\")").unwrap();
    let locales = Locales::find(&dir).unwrap();
    assert_eq!(fauri_loc::init(&locales, &lang("en"), "English").unwrap(), ["assets/locales/locales.ron", "assets/locales/en/ui.ftl"]);
    assert!(fauri_loc::init(&locales, &lang("en"), "English").is_err());
    assert_eq!(fauri_loc::add(&locales, &lang("pt-BR"), "Português (Brasil)").unwrap(), ["assets/locales/pt-BR/ui.ftl", "assets/locales/locales.ron"]);
    assert!(fauri_loc::add(&locales, &lang("pt-BR"), "Português").unwrap_err().contains("already"));
    assert!(fauri_loc::add(&locales, &Lang::pseudo_accents(), "x").is_err());
    let (_, manifest) = locales.manifest().unwrap();
    assert_eq!(manifest.languages[1].name, "Português (Brasil)");
    let report = fauri_loc::check(&locales);
    assert_eq!(report.errors(), 0, "{:?}", report.findings);
}

#[test]
fn add_keeps_comments_and_layout() {
    let dir = common::fixture("plain");
    let locales = Locales::find(&dir).unwrap();
    fauri_loc::add(&locales, &lang("de"), "Deutsch").unwrap();
    let text = std::fs::read_to_string(locales.manifest_file()).unwrap();
    assert!(text.contains("        (id: \"ru\", name: \"Русский\"), // a comment kept\n        (id: \"de\", name: \"Deutsch\"),\n    ],"), "{text}");
    assert!(dir.join("assets/locales/de/menu.ftl").is_file() && dir.join("assets/locales/de/old.ftl").is_file());
}

#[test]
fn a_broken_manifest_is_never_touched() {
    let dir = common::fixture("plain");
    let locales = Locales::find(&dir).unwrap();
    std::fs::write(locales.manifest_file(), "(source: \"en\", languages: [").unwrap();
    assert!(fauri_loc::add(&locales, &lang("de"), "Deutsch").is_err());
    assert!(fauri_loc::extract(&locales, false).is_err());
    assert_eq!(std::fs::read_to_string(locales.manifest_file()).unwrap(), "(source: \"en\", languages: [");
    assert_eq!(fauri_loc::check(&locales).findings[0].code, "manifest");
}
