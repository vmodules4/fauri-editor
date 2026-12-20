//! `fauri loc export | import | pull | convert`: tables for translators, and older formats.

use std::path::{Path, PathBuf};

use fauri_loc::{Format, ImportOptions, Imported, Lang, Locales};

use crate::Args;

fn langs(args: &Args) -> Result<Vec<Lang>, String> {
    args.all("--lang").iter().map(|id| Lang::parse(&id.to_string_lossy()).map_err(|error| format!("--lang {}: {error}", id.display()))).collect()
}

fn options(args: &Args) -> Result<ImportOptions, String> {
    Ok(ImportOptions { langs: langs(args)?, dry_run: args.flag("--dry-run"), source: args.flag("--source"), clear_empty: args.flag("--clear-empty") })
}

pub fn export(locales: &Locales, args: &Args) -> Result<bool, String> {
    let format = args.value("--to").and_then(Format::parse).ok_or("fauri loc export --to csv|xliff [--out <file or folder>] [--lang <id>]...")?;
    for file in fauri_loc::export(locales, format, args.value("--out").map(Path::new), &langs(args)?)? {
        println!("wrote {}", file.display());
    }
    Ok(true)
}

pub fn import(locales: &Locales, args: &Args, file: &str) -> Result<bool, String> {
    let options = options(args)?;
    report(&fauri_loc::import(locales, Path::new(file), &options)?, &options, args.flag("--json"))
}

pub fn pull(locales: &Locales, args: &Args) -> Result<bool, String> {
    let options = options(args)?;
    report(&fauri_loc::pull(locales, &options)?, &options, args.flag("--json"))
}

fn report(done: &Imported, options: &ImportOptions, json: bool) -> Result<bool, String> {
    if json {
        println!("{}", serde_json::to_string(done).map_err(|error| error.to_string())?);
        return Ok(done.problems.is_empty());
    }
    let verb = if options.dry_run { "would change" } else { "changed" };
    for (lang, key) in &done.changed {
        println!("{verb} \"{key}\" ({lang})");
    }
    for (lang, key) in &done.removed {
        println!("{} \"{key}\" ({lang})", if options.dry_run { "would remove" } else { "removed" });
    }
    for problem in &done.problems {
        println!("problem: {problem}");
    }
    let files = if done.files.is_empty() { "no file".to_owned() } else { done.files.join(", ") };
    println!("loc import: {} message(s) {verb}, {} removed, {} problem(s); {files}{}", done.changed.len(), done.removed.len(), done.problems.len(), if options.dry_run { " (dry run: nothing written)" } else { "" });
    Ok(done.problems.is_empty())
}

pub fn convert(file: &str, args: &Args) -> Result<bool, String> {
    let out = args.value("--out").map(PathBuf::from).ok_or("fauri loc convert <file.json|file.txt> --out <file.ftl>")?;
    let done = fauri_loc::convert(Path::new(file))?;
    fauri_loc::write(&out, &done.ftl)?;
    for (old, new) in &done.renamed {
        println!("renamed {old} -> {new}");
    }
    for problem in &done.problems {
        println!("problem: {problem}");
    }
    println!("loc convert: {} message(s) written to {}, {} renamed, {} left out", done.count, out.display(), done.renamed.len(), done.problems.len());
    Ok(done.problems.is_empty())
}
