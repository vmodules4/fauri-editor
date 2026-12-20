//! Older formats as Fluent: flat JSON with `{{name}}`, tab-separated lines.

mod common;

#[test]
fn flat_json_becomes_a_table() {
    let dir = common::scratch("json");
    let file = dir.join("lang-en.json");
    std::fs::write(&file, "{\n    \"free-stuff\": \"Free Stuff\",\n    \"outfit\": \"{{name}} Outfit\",\n    \"start_countdown\": \"Starting in\\n{{num}}\",\n    \"a.b\": \"Braces {x} and \\\"quotes\\\" \\u00e9\",\n    \"1st\": \"First\",\n    \"empty\": \"\",\n    \"count\": 3,\n    \"a-b\": \"Taken\"\n}\n").unwrap();
    let done = fauri_loc::convert(&file).unwrap();
    assert_eq!(done.ftl, "free-stuff = Free Stuff\noutfit = { $name } Outfit\nstart_countdown =\n    Starting in\n    { $num }\na-b = Braces { \"{\" }x{ \"}\" } and \"quotes\" é\nkey-1st = First\nempty = { \"\" }\n");
    assert_eq!(done.count, 6);
    assert_eq!(done.renamed, [("a.b".to_owned(), "a-b".to_owned()), ("1st".to_owned(), "key-1st".to_owned())]);
    assert_eq!(done.problems, ["line 8: \"count\": the value is not a string", "line 9: \"a-b\" becomes \"a-b\", which an earlier key became too"]);
    let read = fauri_locale::tools::read(&done.ftl);
    assert!(read.errors.is_empty());
}

#[test]
fn tab_separated_lines_become_a_table() {
    let dir = common::scratch("tsv");
    let file = dir.join("manual.txt");
    std::fs::write(&file, "cover.line1\tMANUAL\r\n\r\nswitch.description\tToggle the switches, then press ENTER.\r\nbroken line\r\n").unwrap();
    let done = fauri_loc::convert(&file).unwrap();
    assert_eq!(done.ftl, "cover-line1 = MANUAL\nswitch-description = Toggle the switches, then press ENTER.\n");
    assert_eq!(done.problems, ["line 4: \"broken line\": no tab between key and text"]);
}

#[test]
fn converted_texts_go_out_and_back_unchanged() {
    let dir = common::scratch("convert-trip");
    let file = dir.join("texts.json");
    std::fs::write(&file, "{\"a\": \"Braces {x}\", \"b\": \"  spaced  \", \"c\": \"\", \"d\": \"two\\n\\nlines {{n}}\", \"e\": \"[not] *a* .variant\"}").unwrap();
    let done = fauri_loc::convert(&file).unwrap();
    assert!(done.problems.is_empty(), "{:?}", done.problems);
    std::fs::write(dir.join("project.ron"), "(name: \"C\")").unwrap();
    let locales = fauri_loc::Locales::find(&dir).unwrap();
    fauri_loc::init(&locales, &fauri_loc::Lang::parse("en").unwrap(), "English").unwrap();
    fauri_loc::add(&locales, &fauri_loc::Lang::parse("ru").unwrap(), "Русский").unwrap();
    std::fs::write(dir.join("assets/locales/en/ui.ftl"), &done.ftl).unwrap();
    std::fs::write(dir.join("assets/locales/ru/ui.ftl"), &done.ftl).unwrap();
    let csv = fauri_loc::export(&locales, fauri_loc::Format::Csv, None, &[]).unwrap().remove(0);
    std::fs::write(dir.join("assets/locales/ru/ui.ftl"), "").unwrap();
    let back = fauri_loc::import(&locales, &csv, &fauri_loc::ImportOptions::default()).unwrap();
    assert!(back.problems.is_empty(), "{:?}", back.problems);
    assert_eq!(std::fs::read_to_string(dir.join("assets/locales/ru/ui.ftl")).unwrap(), done.ftl);
}
