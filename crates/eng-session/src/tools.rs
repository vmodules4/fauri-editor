//! The programs a session runs and where they are: the converter (`asset-import`), Blender,
//! Blender's scripts of the engine, the project's editor. Each is looked for when it is needed,
//! so one installed while the hub runs is found.
//!
//! * the converter: `ENG_ASSET_IMPORT`, beside this executable, else the newest build in a
//!   Cargo target folder above the project or above this executable;
//! * Blender: `BLENDER`, the hub's settings (`eng set blender <file>`), the one the hub
//!   installed (`toolchain`), `blender` on the PATH;
//! * `eng`: `ENG_CLI`, beside this executable, else the newest build as for the converter;
//! * the scripts (`export_glb.py` and the add-on): `blender/` beside this executable, else the
//!   sources this was built from.

use std::path::{Path, PathBuf};
use std::process::Command;

use eng_editor_api::project;
use serde::{Deserialize, Serialize};

use crate::game::Game;

const EXE: &str = std::env::consts::EXE_SUFFIX;

/// What the person chose, kept in the user's local app data (`eng-hub/settings.ron`).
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
}

impl Settings {
    fn file() -> Option<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(PathBuf::from)?;
        Some(base.join("eng-hub").join("settings.ron"))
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

/// This executable's folder.
fn beside() -> Option<PathBuf> {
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
    from_env("ENG_ASSET_IMPORT").or_else(|| newest("asset-import", &game.dir)).ok_or_else(|| "The converter (asset-import) is not found: build the hub (editor/build-hub.ps1), or set ENG_ASSET_IMPORT.".to_owned())
}

pub fn blender() -> Result<PathBuf, String> {
    let chosen = Settings::load().blender.filter(|file| file.is_file());
    let on_path = || std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|folder| folder.join(format!("blender{EXE}"))).find(|file| file.is_file()));
    let managed = || crate::toolchain::managed().ok().filter(|file| file.is_file());
    from_env("BLENDER").or(chosen).or_else(managed).or_else(on_path).ok_or_else(|| "Blender is not found: install it from the hub (or `eng tools install`), or say where it is with `eng set blender <file>`.".to_owned())
}

/// The `eng` command, which Blender's add-on calls.
pub fn eng() -> Result<PathBuf, String> {
    let own = std::env::current_exe().ok().filter(|file| file.file_stem().is_some_and(|name| name == "eng"));
    from_env("ENG_CLI").or(own).or_else(|| newest("eng", Path::new(""))).ok_or_else(|| "The engine's command (eng) is not found beside the hub.".to_owned())
}

/// The folder of the engine's Blender scripts.
pub fn scripts() -> Result<PathBuf, String> {
    let built = beside().map(|folder| folder.join("blender"));
    let sources = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../blender"));
    built.into_iter().chain([sources]).find(|folder| folder.join("export_glb.py").is_file()).map(|folder| crate::game::clean(&folder)).ok_or_else(|| "The engine's Blender scripts (export_glb.py) are not found beside the hub.".to_owned())
}

/// The engine's editor, for a project without its own: its package and its built executable.
const ENGINE_EDITOR: (&str, &str) = ("eng-editor-app", "eng-editor");

/// The command that starts the project's editor on it: the executable built beside this one
/// (`<package>.exe`, a built hub's folder), else `cargo run` of the package - the project's own
/// (`project.ron`'s `editor`) in the project's Cargo workspace, the engine's in this one's.
pub fn editor(game: &Game) -> Result<Command, String> {
    let name = game.project.editor.as_deref().unwrap_or(ENGINE_EDITOR.1);
    // Not looked for in a Cargo target folder, where such a file is whatever was built last.
    let built = beside().filter(|folder| !folder.components().any(|part| part.as_os_str() == "target")).map(|folder| folder.join(format!("{name}{EXE}"))).filter(|file| file.is_file());
    let mut command = match built {
        Some(file) => Command::new(file),
        None => {
            let (package, workspace) = match &game.project.editor {
                Some(package) => (package.clone(), project::workspace_of(&game.dir).ok_or("the project is in no Cargo workspace")?),
                None => (ENGINE_EDITOR.0.to_owned(), project::workspace_of(Path::new(env!("CARGO_MANIFEST_DIR"))).ok_or("the engine's editor is not on this machine")?),
            };
            let mut cargo = Command::new("cargo");
            cargo.args(["run", "-p", &package, "--"]).current_dir(workspace);
            cargo
        }
    };
    command.arg("--project").arg(&game.dir);
    Ok(command)
}
