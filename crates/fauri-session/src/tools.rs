//! The programs a session runs and where they are: the converter (`asset-import`), Blender,
//! Blender's scripts of the engine, the editor. Each is looked for when it is needed,
//! so one installed while the hub runs is found.
//!
//! * the converter: `FAURI_ASSET_IMPORT`, beside this executable, else the newest build in a
//!   Cargo target folder above the project or above this executable;
//! * Blender: `BLENDER`, the one chosen in the hub (its Setup page, or `fauri set blender
//!   <file>`; the hub's own install chooses itself), the hub's own if it is there, `blender`
//!   on the PATH. Others on the machine are only offered (`blenders`);
//! * `fauri`: `FAURI_CLI`, beside this executable, else the newest build as for the converter;
//! * the scripts (`export_glb.py` and the add-on): `blender/` beside this executable, else the
//!   sources this was built from.

use std::path::{Path, PathBuf};
use std::process::Command;

use fauri_editor_api::project;
use serde::{Deserialize, Serialize};

use crate::game::Game;

const EXE: &str = std::env::consts::EXE_SUFFIX;

/// What the person chose, kept in the user's local app data (`fauri-hub/settings.ron`).
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub blender: Option<PathBuf>,
    /// What the Blender in use was last prepared with (`toolchain::prepare`).
    #[serde(default)]
    pub prepared: Option<String>,
    /// The projects whose `after_import` action runs after each import (the hub's switch).
    #[serde(default)]
    pub after_import: Vec<PathBuf>,
    /// The Blenders the search of the disks found (`blenders::search`): offered from then on.
    #[serde(default)]
    pub blenders: Vec<PathBuf>,
    /// What the hub does about a newer version of itself (`update`).
    #[serde(default)]
    pub updates: Updates,
    /// The disks were searched once: the hub does it by itself only the first time.
    #[serde(default)]
    pub searched: bool,
}

/// A newer hub is offered with a button, installed without asking, or not looked for.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Updates {
    #[default]
    Ask,
    Auto,
    Off,
}

impl Settings {
    fn file() -> Option<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(PathBuf::from)?;
        Some(hub_folder(&base).join("settings.ron"))
    }

    pub fn load() -> Self {
        Self::file().and_then(|file| std::fs::read_to_string(file).ok()).and_then(|text| ron::from_str(&text).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let file = Self::file().ok_or("no folder for the settings")?;
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).map_err(|error| error.to_string())?;
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default()).map_err(|error| error.to_string())?;
        std::fs::write(file, text).map_err(|error| error.to_string())
    }
}

/// The hub's folder in `base` (the user's local app data). It was `eng-hub` before the engine
/// had its name: a folder of that name becomes this one, with what the person chose in it.
pub fn hub_folder(base: &Path) -> PathBuf {
    let (folder, before) = (base.join("fauri-hub"), base.join("eng-hub"));
    if !folder.exists() && before.is_dir() {
        let _ = std::fs::rename(before, &folder);
    }
    folder
}

/// This executable's folder.
pub(crate) fn beside() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|file| file.is_file())
}

/// The newest `<name>` among this executable's folder and the Cargo target folders above
/// `start` and above this executable.
fn newest(name: &str, start: &Path) -> Option<PathBuf> {
    let file = format!("{name}{EXE}");
    let mut found: Vec<PathBuf> = beside().map(|folder| folder.join(&file)).into_iter().collect();
    let own = beside().unwrap_or_default();
    for folder in start.ancestors().chain(own.ancestors()) {
        for profile in ["release", "debug"] {
            found.push(folder.join("target").join(profile).join(&file));
        }
    }
    let modified = |file: &PathBuf| std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
    found.into_iter().filter(|file| file.is_file()).max_by_key(modified)
}

pub fn converter(game: &Game) -> Result<PathBuf, String> {
    from_env("FAURI_ASSET_IMPORT").or_else(|| newest("asset-import", &game.dir)).ok_or_else(|| "The converter (asset-import) is not found: build the hub (`cargo hub` in the editor), or set FAURI_ASSET_IMPORT.".to_owned())
}

pub fn blender() -> Result<PathBuf, String> {
    let chosen = Settings::load().blender.filter(|file| file.is_file());
    let on_path = || std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|folder| folder.join(format!("blender{EXE}"))).find(|file| file.is_file()));
    let managed = || crate::toolchain::managed().ok().filter(|file| file.is_file());
    from_env("BLENDER").or(chosen).or_else(managed).or_else(on_path).ok_or_else(|| "No Blender is chosen: pick one on the hub's Setup page (`fauri tools` lists them, `fauri set blender <file>` picks), or let the hub download its own (`fauri tools install`).".to_owned())
}

/// The `fauri` command, which Blender's add-on calls.
pub fn fauri() -> Result<PathBuf, String> {
    let own = std::env::current_exe().ok().filter(|file| file.file_stem().is_some_and(|name| name == "fauri"));
    from_env("FAURI_CLI").or(own).or_else(|| newest("fauri", Path::new(""))).ok_or_else(|| "The engine's command (fauri) is not found beside the hub.".to_owned())
}

/// The command of a project's action (`project.ron`) in its folder: the program `fauri` is the
/// one found as above, `cargo` the one of the compiler in use (`compiler`), and every action gets that one in `FAURI_CLI` (a project's script calls
/// it so).
pub fn action(program: &str, args: &[String], dir: &Path) -> Command {
    let fauri = fauri().ok();
    let mut command = match (program, &fauri) {
        ("fauri", Some(file)) => Command::new(file),
        // By the compiler in use (the hub's own on a machine without Rust).
        ("cargo", _) => crate::compiler::cargo(dir).unwrap_or_else(|_| Command::new(program)),
        _ => Command::new(program),
    };
    command.args(args).current_dir(dir);
    if let Some(file) = fauri {
        command.env("FAURI_CLI", file);
    }
    command
}

/// A command that starts Blender: the add-on in it calls this `fauri` (`FAURI_CLI`), not one it
/// would look for above the game, which a project of its own repository has not.
pub fn blender_command(blender: &Path) -> Command {
    let mut command = Command::new(blender);
    if let Ok(fauri) = fauri() {
        command.env("FAURI_CLI", fauri);
    }
    command
}

/// The folder of the engine's Blender scripts.
pub fn scripts() -> Result<PathBuf, String> {
    let built = beside().map(|folder| folder.join("blender"));
    let sources = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../blender"));
    built.into_iter().chain([sources]).find(|folder| folder.join("export_glb.py").is_file()).map(|folder| crate::game::clean(&folder)).ok_or_else(|| "The engine's Blender scripts (export_glb.py) are not found beside the hub.".to_owned())
}

/// The engine's editor: its package and its built executable.
const ENGINE_EDITOR: (&str, &str) = ("fauri-editor-app", "fauri-editor");

/// The editor's executable built beside this one (a built hub's folder). Not looked for in a
/// Cargo target folder, where such a file is whatever was built last.
pub fn built_editor() -> Option<PathBuf> {
    beside().filter(|folder| !folder.components().any(|part| part.as_os_str() == "target")).map(|folder| folder.join(format!("{}{EXE}", ENGINE_EDITOR.1))).filter(|file| file.is_file())
}

fn cargo_run(package: &str, workspace: PathBuf) -> Command {
    let mut cargo = crate::compiler::cargo(&workspace).unwrap_or_else(|_| Command::new("cargo"));
    cargo.args(["run", "-p", package, "--"]).current_dir(workspace);
    cargo
}

/// The command that starts the editor on the project: the one editor of every project, built
/// beside this executable, else run by Cargo from the editor's sources.
pub fn editor(game: &Game) -> Result<Command, String> {
    let mut command = match built_editor() {
        Some(file) => Command::new(file),
        None => cargo_run(ENGINE_EDITOR.0, project::workspace_of(Path::new(env!("CARGO_MANIFEST_DIR"))).ok_or("the engine's editor is not on this machine")?),
    };
    command.arg("--project").arg(&game.dir);
    Ok(command)
}

/// The command of the program that knows the project's types and writes them with
/// `--registry`: the package the project names (`types` in `project.ron`), run by Cargo in the
/// project's workspace; the editor for a project that names none.
pub fn types_writer(game: &Game) -> Result<Command, String> {
    let Some(package) = &game.project.types else { return editor(game) };
    let mut command = cargo_run(package, project::workspace_of(&game.dir).ok_or("the project is in no Cargo workspace")?);
    command.arg("--project").arg(&game.dir);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hub_takes_over_what_was_kept_before_it_had_its_name() {
        let base = std::env::temp_dir().join(format!("fauri-hub-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("eng-hub")).unwrap();
        std::fs::write(base.join("eng-hub/projects.ron"), "[\"a\"]").unwrap();
        let folder = hub_folder(&base);
        assert_eq!(std::fs::read_to_string(folder.join("projects.ron")).unwrap(), "[\"a\"]");
        assert!(!base.join("eng-hub").exists());
        // Once: what is kept now is not written over.
        std::fs::create_dir_all(base.join("eng-hub")).unwrap();
        assert_eq!(std::fs::read_to_string(hub_folder(&base).join("projects.ron")).unwrap(), "[\"a\"]");
        std::fs::remove_dir_all(&base).unwrap();
    }
}
