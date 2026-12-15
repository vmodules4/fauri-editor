//! A new scene or prefab: a `.blend` made from the engine's template (`new_blend.py`: a
//! scene has a floor, a cube and a lamp to start from; a prefab has its collection and root)
//! in the folder the import list takes sources from without a line - `art/scenes`,
//! `art/prefabs` - and imported at once, so it is in the editor when Blender opens it.

use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::game::Game;
use crate::run::run;
use crate::tools;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Scene,
    Prefab,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Scene => "scene",
            Kind::Prefab => "prefab",
        }
    }

    /// Where its sources are, below the project, and its assets, below the assets folder.
    fn folders(self) -> (&'static str, &'static str) {
        match self {
            Kind::Scene => ("art/scenes", "scenes"),
            Kind::Prefab => ("art/prefabs", "prefabs"),
        }
    }
}

/// A name a file, a collection and an asset path can all carry.
pub fn name_ok(name: &str) -> Result<(), String> {
    let fine = !name.is_empty() && name.len() <= 48 && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !name.starts_with(|c: char| c.is_ascii_digit());
    if fine { Ok(()) } else { Err(format!("\"{name}\" cannot be a name: small Latin letters, digits and _ (not a digit first)")) }
}

/// Where the new file goes; an error when the name is taken.
pub fn place(game: &Game, kind: Kind, name: &str) -> Result<PathBuf, String> {
    name_ok(name)?;
    let (folder, target) = kind.folders();
    let blend = game.dir.join(folder).join(format!("{name}.blend"));
    let asset = game.assets.join(target).join(format!("{name}.bsn"));
    if blend.exists() || asset.exists() {
        return Err(format!("there is a {} named {name} already", kind.word()));
    }
    Ok(blend)
}

/// Makes the `.blend`; the import list is made when the project has none. The file is not
/// imported yet.
pub fn create(game: &Game, kind: Kind, name: &str) -> Result<PathBuf, String> {
    let blend = place(game, kind, name)?;
    if !game.list().is_file() {
        let text = format!("// What the game's assets are made of (the editor's asset-import). The .blend files below\n// art/scenes and art/prefabs need no line here.\n(\n    generator: \"{} asset-import\",\n)\n", game.project.name);
        std::fs::write(game.list(), text).map_err(|error| error.to_string())?;
    }
    std::fs::create_dir_all(blend.parent().unwrap_or(&game.dir)).map_err(|error| error.to_string())?;
    let target = format!("{}/{name}.bsn", kind.folders().1);
    let mut command = Command::new(tools::blender()?);
    command.env("ENG_SESSION_JOB", "1").args(["--background", "--python-exit-code", "1", "--python"]).arg(tools::scripts()?.join("new_blend.py")).arg("--").arg(&blend).arg(kind.word()).arg(target);
    let done = run(&mut command)?;
    if !done.ok || !blend.is_file() {
        return Err(format!("making {} failed:\n{}", game.relative(&blend), done.tail(8)));
    }
    Ok(blend)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_plain() {
        assert!(name_ok("kitchen_2").is_ok());
        for bad in ["", "Kitchen", "2nd", "a b", "a/b", "стол"] {
            assert!(name_ok(bad).is_err(), "{bad}");
        }
    }
}
