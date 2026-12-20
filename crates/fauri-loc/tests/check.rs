//! `check` on a project with a mistake of every kind the project adds to the engine's checks.

mod common;

use fauri_loc::Locales;

#[test]
fn every_project_mistake_is_found() {
    let dir = common::fixture("broken");
    common::no_engine_font(&dir);
    common::put_font(&dir, "fonts/latin.ttf", &common::latin());
    common::put_font(&dir, "fonts/title.ttf", &format!("{}ФикстураФИКСТУРАОсталимдужнеНчвоягр", common::latin()));
    let report = fauri_loc::check(&Locales::find(&dir).unwrap());
    let found: Vec<String> = report.findings.iter().map(|finding| format!("{} {}:{}", finding.code, finding.file, finding.line)).collect();
    let expected = [
        "table-missing assets/locales/en/gone.ftl:0",
        "table-unlisted assets/locales/en/extra.ftl:0",
        "asset-missing assets/locales/locales.ron:0",
        "asset-unlisted assets/locales/ru/assets/ui/new.png:0",
        "table-missing assets/locales/ru/gone.ftl:0",
        "missing-letter assets/locales/ru/ui.ftl:1",
        "plural-missing assets/locales/ru/ui.ftl:4",
        "unknown-key assets/scenes/menu.bsn:17",
        "unknown-key src/main.rs:6",
        "lang-unlisted assets/locales/de:0",
        "font-gap assets/locales/ru/ui.ftl:1",
        "missing-capital assets/locales/ru/ui.ftl:1",
        "value-unset assets/locales/en/ui.ftl:11",
        "label-unkeyed assets/scenes/menu.bsn:22",
    ];
    let mut expected: Vec<String> = expected.iter().map(|line| line.to_string()).collect();
    let mut found_sorted = found.clone();
    expected.sort();
    found_sorted.sort();
    assert_eq!(found_sorted, expected);
    assert_eq!(report.errors(), 9);
    // `$platform` is a global, `$count` is given by `.set`: only `$name` is reported.
    let unset = report.findings.iter().find(|finding| finding.code == "value-unset").unwrap();
    assert_eq!(unset.text, "\"greet\" uses $name, which no loc!(\"greet\", …) in the code passes (first at src/main.rs:10), nor `.set`");
}
