//! `locales.ron` changed in its text: comments, order and layout kept.

use fauri_loc::ron_edit::{add_language, set_assets, set_tables};

const FILE: &str = "(\n    source: \"en\",\n    languages: [\n        (id: \"en\", name: \"English\"),\n        // In work.\n        (id: \"ru\", name: \"Русский\", assets: [\"a.png\", \"b.png\"]),\n    ],\n    tables: [\"ui\", \"manual\"], // the files\n)\n";

#[test]
fn one_line_lists_stay_on_one_line() {
    let out = set_tables(FILE, &["ui".into(), "manual".into(), "hud".into()]).unwrap();
    assert!(out.contains("    tables: [\"ui\", \"manual\", \"hud\"], // the files\n"));
    let out = set_tables(FILE, &["ui".into()]).unwrap();
    assert!(out.contains("    tables: [\"ui\"], // the files\n"), "{out}");
    let out = set_assets(FILE, "ru", &["b.png".into()]).unwrap();
    assert!(out.contains("assets: [\"b.png\"]),"), "{out}");
    assert_eq!(out.replace("assets: [\"b.png\"]", "assets: [\"a.png\", \"b.png\"]"), FILE);
}

#[test]
fn many_line_lists_get_a_line_per_item() {
    let file = FILE.replace("[\"ui\", \"manual\"]", "[\n        \"ui\",\n        // Long texts.\n        \"manual\",\n    ]");
    let out = set_tables(&file, &["manual".into(), "hud".into()]).unwrap();
    assert_eq!(out, file.replace("        \"ui\",\n", "").replace("        \"manual\",\n", "        \"manual\",\n        \"hud\",\n"));
}

#[test]
fn a_language_and_a_field_are_added() {
    let out = add_language(FILE, "pt-BR", "Português (Brasil)").unwrap();
    assert!(out.contains("assets: [\"a.png\", \"b.png\"]),\n        (id: \"pt-BR\", name: \"Português (Brasil)\"),\n    ],"), "{out}");
    let out = set_assets(&out, "en", &["logo.png".into()]).unwrap();
    assert!(out.contains("(id: \"en\", name: \"English\", assets: [\"logo.png\"]),"), "{out}");
    let bare = "(source: \"en\", languages: [(id: \"en\", name: \"English\")])";
    assert_eq!(set_tables(bare, &["ui".into()]).unwrap(), "(source: \"en\", languages: [(id: \"en\", name: \"English\")], tables: [\"ui\"])");
}

#[test]
fn a_broken_file_is_refused() {
    assert!(set_tables("(source: \"en\", languages: [", &["ui".into()]).is_err());
    assert!(add_language(FILE, "en", "English").is_err());
}
