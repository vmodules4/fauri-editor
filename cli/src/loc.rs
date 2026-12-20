//! `fauri loc`: the game's translated texts (`assets/locales/`), see `fauri-loc` and `USAGE`.

use std::path::Path;

use fauri_loc::{Lang, Locales};

use crate::Args;
use crate::loc_tables;

const USAGE: &str = "\
fauri loc <command> [<project folder, . by default>]
  check [--json] [--no-state]   every check; exit 1 on errors. It also brings the state files
                                (locales/<lang>/.state.ron) up to date: --no-state for CI
  stats [--json]                per language: translated, missing, stale, words left
  extract [--remove-unused] [--dry-run] [--json]   keys of code and scenes into the tables
  fonts [--write <folder>] [--as-written] [--json]   letters per language, and what no font draws;
                                --write: <lang>.txt per language to cut a font down to, with the
                                upper- and lower-case forms and the number signs (--as-written: not)
  init [--lang en] [--name English]                start: locales.ron and <lang>/ui.ftl
  add <lang> --name <its own name>                 a language: folder, files, locales.ron
  mark <lang> [--key <key>]...                     stale translations confirmed as still right
  export --to csv|xliff [--out <file or folder>] [--lang <id>]...   tables for translators
  import <file.csv|.xlf> [--lang <id>]... [--dry-run] [--source] [--clear-empty]
  pull [--lang <id>]... [--dry-run] [--clear-empty]   import the sheet locales.ron names
  convert <file.json|file.txt> --out <file.ftl>        older texts as a Fluent table, once
  pack <lang> --key <secret-key-file> [--out <dir>] [--version <u32>]   that language's texts,
                                assets and own fonts as a signed content pack (lang-<lang>)
  app-name [--ios <folder>]     the application's name (`app-name`) per language; --ios: write
                                <lang>.lproj/InfoPlist.strings and Info.plist.part there
";

pub fn loc(args: &Args) -> Result<bool, String> {
    let command = args.plain.first().map(String::as_str).unwrap_or_default();
    let with_lang = matches!(command, "add" | "mark" | "import" | "convert" | "pack");
    let folder = args.plain.get(if with_lang { 2 } else { 1 }).map(String::as_str).or(args.value("--game")).unwrap_or(".");
    let locales = Locales::find(Path::new(folder))?;
    let lang = || -> Result<Lang, String> {
        let id = args.plain.get(1).ok_or(format!("fauri loc {command} <lang>"))?;
        Lang::parse(id).map_err(|error| format!("{id}: {error}"))
    };
    let json = args.flag("--json");
    match command {
        "check" => check(&locales, json, !args.flag("--no-state")),
        "stats" => stats(&locales, json),
        "extract" => extract(&locales, json, args.flag("--remove-unused"), args.flag("--dry-run")),
        "export" => loc_tables::export(&locales, args),
        "import" => loc_tables::import(&locales, args, args.plain.get(1).ok_or("fauri loc import <file.csv|.xlf> [<project folder>]")?),
        "pull" => loc_tables::pull(&locales, args),
        "convert" => loc_tables::convert(args.plain.get(1).ok_or("fauri loc convert <file.json|file.txt> --out <file.ftl>")?, args),
        "app-name" => app_name(&locales, args.value("--ios")),
        "fonts" => fonts(&locales, json, args.value("--write"), args.flag("--as-written")),
        "init" => {
            let source = Lang::parse(args.value("--lang").unwrap_or("en")).map_err(|error| error.to_string())?;
            let name = match (args.value("--name"), source.to_string().as_str()) {
                (Some(name), _) => name.to_owned(),
                (None, "en") => "English".to_owned(),
                (None, _) => return Err(format!("fauri loc init --lang {source} --name <the language's own name>")),
            };
            done(fauri_loc::init(&locales, &source, &name)?)
        }
        "add" => {
            let name = args.value("--name").ok_or("fauri loc add <lang> --name <the language's own name, as its menu shows it>")?;
            done(fauri_loc::add(&locales, &lang()?, name)?)
        }
        "mark" => {
            let keys: Vec<String> = args.all("--key").iter().map(|key| key.to_string_lossy().into_owned()).collect();
            let marked = fauri_loc::mark(&locales, &lang()?, &keys)?;
            println!("{} translation(s) of {} confirmed as made from the current source text", marked.len(), lang()?);
            Ok(true)
        }
        "pack" => crate::loc_pack::pack(&locales, &lang()?, args),
        _ => Err(USAGE.to_owned()),
    }
}

fn app_name(locales: &Locales, ios: Option<&str>) -> Result<bool, String> {
    let Some(names) = fauri_loc::app_names(locales)? else {
        println!("no `{}` in the source language: the builds keep their own name", fauri_loc::APP_NAME);
        return Ok(true);
    };
    for name in &names.names {
        println!("{:<10} {}", name.lang, name.name);
    }
    match ios {
        Some(dir) => done(fauri_loc::ios::write_ios(&names, Path::new(dir))?),
        None => Ok(true),
    }
}

fn done(files: Vec<String>) -> Result<bool, String> {
    for file in files {
        println!("wrote {file}");
    }
    Ok(true)
}

fn check(locales: &Locales, json: bool, state: bool) -> Result<bool, String> {
    let report = fauri_loc::check(locales);
    if json {
        println!("{}", serde_json::to_string(&report).map_err(|error| error.to_string())?);
    } else {
        for finding in &report.findings {
            println!("{finding}");
        }
        println!("loc check: {} error(s), {} warning(s)", report.errors(), report.warnings());
    }
    if state && locales.exists() && let Ok(written) = fauri_loc::refresh(locales) && !json {
        for file in written {
            println!("{file}: brought up to date");
        }
    }
    Ok(report.errors() == 0)
}

fn stats(locales: &Locales, json: bool) -> Result<bool, String> {
    let stats = fauri_loc::stats(locales)?;
    if json {
        println!("{}", serde_json::to_string(&stats).map_err(|error| error.to_string())?);
        return Ok(true);
    }
    println!("{:<10} {:>6} {:>10} {:>8} {:>6} {:>11}", "language", "keys", "translated", "missing", "stale", "words left");
    for row in &stats {
        println!("{:<10} {:>6} {:>10} {:>8} {:>6} {:>11}   {}", row.lang.to_string(), row.keys, row.translated, row.missing, row.stale, row.words_left, row.name);
    }
    Ok(true)
}

fn extract(locales: &Locales, json: bool, remove_unused: bool, dry_run: bool) -> Result<bool, String> {
    let done = if dry_run { fauri_loc::extract_dry(locales, remove_unused)? } else { fauri_loc::extract(locales, remove_unused)? };
    if dry_run && !json {
        println!("dry run: nothing is written; a real run would do this:");
    }
    if json {
        println!("{}", serde_json::to_string(&done).map_err(|error| error.to_string())?);
        return Ok(true);
    }
    for change in &done.changes {
        println!("{change}");
    }
    for (key, file) in &done.added {
        println!("added \"{key}\" to {file} (write its text: it says TODO)");
    }
    for (key, file, line) in &done.unused {
        println!("{file}:{line}: \"{key}\" is used by no code or scene (a `loc-used: {key}` comment keeps it; --remove-unused removes it)");
    }
    for key in &done.removed {
        println!("removed \"{key}\" from every language");
    }
    for (file, line) in &done.dynamic {
        println!("{file}:{line}: a key built at run time: name its keys in a `loc-used:` comment");
    }
    println!("loc extract: {} key(s) used, {} added, {} unused, {} removed", done.found, done.added.len(), done.unused.len(), done.removed.len());
    Ok(true)
}

fn fonts(locales: &Locales, json: bool, write: Option<&str>, as_written: bool) -> Result<bool, String> {
    let all = fauri_loc::letters(locales)?;
    if let Some(folder) = write {
        for lang in &all {
            let file = Path::new(folder).join(format!("{}.txt", lang.lang));
            let list = if as_written { lang.letters.clone() } else { lang.full() };
            fauri_loc::write(&file, &format!("{list}\n"))?;
            if !json {
                let what = if as_written { "as written" } else { "with case forms and numbers" };
                println!("wrote {} ({} letters, {what})", file.display(), list.chars().count());
            }
        }
    }
    let ok = all.iter().all(|lang| lang.roles.iter().all(|role| !role.known || role.missing.is_empty()));
    if json {
        println!("{}", serde_json::to_string(&all).map_err(|error| error.to_string())?);
        return Ok(ok);
    }
    for lang in &all {
        println!("{}: {} letters as written: {}", lang.lang, lang.letters.chars().count(), lang.letters);
        if !lang.case_forms.is_empty() {
            println!("  +{} only in upper or lower case: {}", lang.case_forms.chars().count(), lang.case_forms);
        }
        if !lang.numbers.is_empty() {
            println!("  +{} only in numbers: {}", lang.numbers.chars().count(), lang.numbers);
        }
        println!("  {} in all (the list --write writes)", lang.full().chars().count());
        for role in &lang.roles {
            let fonts = if role.fonts.is_empty() { "no fonts known".to_owned() } else { role.fonts.join(", ") };
            let scope = if role.known { "" } else { " (if used for any text)" };
            match role.missing.is_empty() {
                true => println!("  {}: all drawn{scope} [{fonts}]", role.role),
                false => println!("  {}: lacks {}{scope} [{fonts}]", role.role, role.missing),
            }
            if !role.missing_capitals.is_empty() {
                println!("  {}: in capitals also lacks {}", role.role, role.missing_capitals);
            }
        }
    }
    Ok(ok)
}
