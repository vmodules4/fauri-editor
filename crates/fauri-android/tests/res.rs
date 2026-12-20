//! The application's name as Android resources.

use fauri_android::res::{escape, label, qualifier, strings_xml, write};

#[test]
fn language_ids_map_to_qualifiers() {
    let cases = [("ru", "ru"), ("pt-BR", "pt-rBR"), ("sr-Latn", "b+sr+Latn"), ("zh-Hans-CN", "b+zh+Hans+CN"), ("es-419", "b+es+419"), ("fil", "fil")];
    for (lang, want) in cases {
        assert_eq!(qualifier(lang).unwrap(), want, "{lang}");
    }
    assert!(qualifier("").is_err() && qualifier("english").is_err());
}

#[test]
fn names_are_escaped() {
    assert_eq!(escape("Rock & Roll's \"<Run>\""), "Rock &amp; Roll\\'s \\\"&lt;Run&gt;\\\"");
    assert_eq!(escape("@home ?x a@b"), "\\@home ?x a@b");
    assert_eq!(strings_xml("Бег"), "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <string name=\"app_name\">Бег</string>\n</resources>\n");
}

#[test]
fn res_folders_are_written() {
    let dir = std::env::temp_dir().join(format!("fauri-android-res-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let names = [("en", "Run"), ("ru", "Бег"), ("pt-BR", "Corrida")].map(|(lang, name)| (lang.to_owned(), name.to_owned()));
    assert_eq!(write(&dir, &names).unwrap(), ["values", "values-en", "values-ru", "values-pt-rBR"]);
    assert_eq!(std::fs::read_to_string(dir.join("values/strings.xml")).unwrap(), strings_xml("Run"));
    assert_eq!(std::fs::read_to_string(dir.join("values-pt-rBR/strings.xml")).unwrap(), strings_xml("Corrida"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_manifest_label_points_at_the_name() {
    let text = "<manifest>\n    <application android:label=\"Run\" android:hasCode=\"false\">\n        <activity android:name=\"a\" android:label=\"Run\">\n";
    assert_eq!(label(text), "<manifest>\n    <application android:label=\"@string/app_name\" android:hasCode=\"false\">\n        <activity android:name=\"a\" android:label=\"@string/app_name\">\n");
    let bare = "<manifest>\n    <application android:hasCode=\"false\">\n        <activity android:name=\"a\">\n";
    assert_eq!(label(bare), "<manifest>\n    <application android:label=\"@string/app_name\" android:hasCode=\"false\">\n        <activity android:name=\"a\">\n");
}
