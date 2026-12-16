//! Cuts a built hub's folder into the pieces a hub updates itself by
//! (`fauri_session::update`): each program alone and the files beside them, one zip each,
//! with the list of them (`update-<system>.json`: per piece its archive, the archive's SHA-256
//! and size, a hash of what is in it, its files). The list is also written into the folder as
//! `update.json`: what that hub was made from, and its version.
//!
//! The version is the `VERSION` file's; `--dev <mark>` (a build that is no release) adds the
//! mark to it.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::pack::{fail, files, is_program, relative, sha256, sha256_of, zip};

/// (piece, its program); what is left makes the piece `files`.
const PROGRAMS: [(&str, &str); 4] = [("hub", "fauri-hub"), ("editor", "fauri-editor"), ("fauri", "fauri"), ("converter", "asset-import")];
const KEPT: &str = "update.json";

/// One hash of a set of files: of their names and hashes, in order.
fn content(folder: &Path, files: &[PathBuf]) -> Result<String, String> {
    let lines: Result<Vec<String>, String> = files.iter().map(|file| Ok(format!("{}:{}", relative(folder, file), sha256(file)?))).collect();
    Ok(sha256_of(lines?.join("\n").as_bytes()))
}

pub fn make(folder: &Path, system: &str, out: &Path, dev: Option<&str>) -> Result<(), String> {
    let folder = folder.canonicalize().map_err(|error| fail(folder, error))?;
    std::fs::create_dir_all(out).map_err(|error| fail(out, error))?;
    let version = match dev {
        Some(mark) => format!("{}-dev.{mark}", crate::version()?),
        None => crate::version()?,
    };
    let aside = |file: &PathBuf| file.file_name().is_some_and(|name| name == KEPT || name.to_string_lossy().contains(".old"));
    let mut left: Vec<PathBuf> = files(&folder)?.into_iter().filter(|file| !aside(file)).collect();
    let mut pieces = Vec::new();
    for (name, program) in PROGRAMS.into_iter().map(|(name, program)| (name, Some(program))).chain([("files", None)]) {
        let is_it = |file: &PathBuf| match program {
            Some(program) => file.parent() == Some(folder.as_path()) && is_program(file) && file.file_stem().is_some_and(|stem| stem == program),
            None => true,
        };
        let (taken, rest): (Vec<PathBuf>, Vec<PathBuf>) = left.into_iter().partition(is_it);
        left = rest;
        if taken.is_empty() {
            return Err(format!("the piece {name} has no files in {}", folder.display()));
        }
        let asset = format!("FauriHub-{system}-{name}.zip");
        let archive = out.join(&asset);
        zip(&folder, &taken, &archive)?;
        let size = std::fs::metadata(&archive).map_err(|error| fail(&archive, error))?.len();
        println!("{name:<10} {:>6.1} MB  {} file(s)", size as f64 / (1024.0 * 1024.0), taken.len());
        let names: Vec<String> = taken.iter().map(|file| relative(&folder, file)).collect();
        pieces.push(json!({ "name": name, "asset": asset, "sha256": sha256(&archive)?, "size": size, "content": content(&folder, &taken)?, "files": names }));
    }
    let list = serde_json::to_string_pretty(&json!({ "version": version, "pieces": pieces })).map_err(|error| error.to_string())?;
    for file in [out.join(format!("update-{system}.json")), folder.join(KEPT)] {
        std::fs::write(&file, &list).map_err(|error| fail(&file, error))?;
    }
    println!("{version}");
    Ok(())
}
