use super::*;

fn keys(source: &str) -> Vec<&str> {
    source.lines().filter_map(|line| line.split_once(" =").map(|(key, _)| key)).filter(|key| !key.is_empty() && !key.starts_with([' ', '#', '*', '['])).collect()
}

#[test]
fn every_key_is_in_every_language() {
    for (lang, name, source) in TABLES.iter().filter(|(lang, _, _)| *lang != LANGS[0]) {
        let english = TABLES.iter().find(|(id, other, _)| *id == LANGS[0] && other == name).map_or("", |table| table.2);
        assert_eq!(keys(english), keys(source), "{lang}/{name}.ftl");
    }
}

#[test]
fn tables_parse_and_resolve() {
    let mut catalog = catalog();
    let problems = Loc::new("home-problems").with("count", 3.0);
    assert_eq!(catalog.text(&problems), "3 problems");
    catalog.set_lang(lang_of("ru"));
    assert_eq!(catalog.text(&problems), "3 проблемы");
    assert_eq!(catalog.text(&Loc::new("sources-create").with("kind", "scene")), "Создать сцену");
    catalog.set_lang(Lang::pseudo_accents());
    assert_ne!(catalog.text(&Loc::new("home-open")), "Open");
}
