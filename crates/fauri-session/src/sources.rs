//! The project's sources: the `.blend` files its import list converts (section `blender`), as
//! the converter itself lists them (`asset-import --blender <list> <assets> --list`), so the
//! list's format is read in one place.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::game::Game;
use crate::run::run;
use crate::tools;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// The export the converter reads, below the project (`art/export/manual.glb`): the
    /// source's name in the list and everywhere here.
    pub source: String,
    /// What it becomes, below the assets (`prefabs/manual.bsn`).
    pub target: String,
    pub blend: PathBuf,
    pub glb: PathBuf,
}

impl Source {
    /// Blender's add-on holds this file while it exports the source itself (see `import`).
    pub fn claim(&self) -> PathBuf {
        self.glb.with_extension("claim")
    }
}

pub fn list(game: &Game) -> Result<Vec<Source>, String> {
    if !game.list().is_file() {
        return Ok(Vec::new());
    }
    let done = run(Command::new(tools::converter(game)?).arg("--blender").arg(game.list()).arg(&game.assets).arg("--list"))?;
    if !done.ok {
        return Err(format!("the import list cannot be read:\n{}", done.tail(6)));
    }
    Ok(done.text.lines().filter_map(|line| line.split_once('\t')).map(|(source, target)| of(game, source.trim(), target.trim())).collect())
}

fn of(game: &Game, source: &str, target: &str) -> Source {
    let glb = game.dir.join(source);
    Source { source: source.to_owned(), target: target.to_owned(), blend: blend_of(&glb), glb }
}

/// `<folder>/export/<name>.glb` is the export of `<folder>/<name>.blend`.
fn blend_of(glb: &Path) -> PathBuf {
    let folder = glb.parent().and_then(Path::parent).unwrap_or(Path::new(""));
    folder.join(format!("{}.blend", glb.file_stem().unwrap_or_default().to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_the_export_of_the_blend_above_it() {
        assert_eq!(blend_of(Path::new("game/art/export/manual.glb")), Path::new("game/art/manual.blend"));
        assert_eq!(blend_of(Path::new("game/art/rooms/export/a.b.glb")), Path::new("game/art/rooms/a.b.blend"));
    }
}
