//! `fauri check-names [--game <folder>]`: the engine's and the editor's crates the game builds
//! with do not name the game. The words are the game's (`names` in project.ron), the crates
//! are the `fauri-*` packages of the game's workspaces outside the game's folder, wherever Cargo
//! takes them from (a folder beside it, a work folder's clone, a git checkout). Exit 1 when
//! one does.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use fauri_editor_api::project::workspace_of;
use serde_json::Value;

use crate::Args;

/// The `fauri-*` package folders of the workspace, outside `game`.
fn engine_crates(manifest: &Path, game: &Path) -> Result<Vec<PathBuf>, String> {
    let done = Command::new("cargo").args(["metadata", "--format-version", "1", "--manifest-path"]).arg(manifest).output().map_err(|error| format!("cannot start cargo: {error}"))?;
    if !done.status.success() {
        return Err(format!("cargo metadata failed for {}:\n{}", manifest.display(), String::from_utf8_lossy(&done.stderr)));
    }
    let json: Value = serde_json::from_slice(&done.stdout).map_err(|error| error.to_string())?;
    let packages = json["packages"].as_array().cloned().unwrap_or_default();
    Ok(packages
        .iter()
        .filter(|package| package["name"].as_str().is_some_and(|name| name.starts_with("fauri-")))
        .filter_map(|package| Some(Path::new(package["manifest_path"].as_str()?).parent()?.to_path_buf()))
        .filter(|folder| !folder.starts_with(game))
        .collect())
}

/// Every file of the crate, outside build folders.
fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for item in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                files(&path, found);
            }
        } else {
            found.push(path);
        }
    }
}

pub fn check_names(args: &Args) -> Result<bool, String> {
    let game = fauri_session::Game::above(Path::new(args.value("--game").unwrap_or(".")))?;
    let words = &game.project.names;
    if words.is_empty() {
        println!("{}: project.ron has no `names` to look for", game.project.name);
        return Ok(true);
    }
    let mut manifests: Vec<PathBuf> = workspace_of(&game.dir).map(|dir| dir.join("Cargo.toml")).into_iter().collect();
    manifests.extend(game.project.android.iter().map(|build| game.dir.join(&build.workspace)));
    let mut crates = BTreeSet::new();
    for manifest in manifests.iter().filter(|manifest| manifest.is_file()) {
        crates.extend(engine_crates(manifest, &game.dir)?);
    }
    let mut all = Vec::new();
    for folder in &crates {
        files(folder, &mut all);
    }
    let mut problems = 0;
    for file in &all {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        for (number, line) in text.lines().enumerate() {
            if words.iter().any(|word| line.contains(word.as_str())) && !game.project.names_except.iter().any(|except| line.contains(except.as_str())) {
                problems += 1;
                println!("{}:{}: {}", file.display(), number + 1, line.trim());
            }
        }
    }
    println!("check-names: {} ({} engine and editor crates, {} files)", if problems == 0 { "OK".to_owned() } else { format!("FAILED, {problems} line(s) name {}", game.project.name) }, crates.len(), all.len());
    Ok(problems == 0)
}
