//! One source -> the game's assets: Blender exports the `.blend` without its window
//! (`export_glb.py`), the converter turns the export into scenes, meshes and materials, and
//! `import.lock` records what they were made of. When Blender's add-on has exported the file
//! itself (a person saved it), only the converter runs.
//!
//! The add-on holds a claim file beside the export from the save until it has asked for the
//! import, so the session does not start a second Blender on a file that is being exported.

use std::path::PathBuf;
use std::process::Command;

use crate::game::{Game, clean};
use crate::lock::Lock;
use crate::run::run;
use crate::sources::Source;
use crate::tools;

#[derive(Debug, Clone, PartialEq)]
pub enum From {
    /// The `.blend`, through Blender.
    Blend,
    /// The export the add-on wrote, with the `.blend` files the source links.
    Exported { links: Vec<PathBuf> },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// A program is missing (`blender`, `converter`): one problem, whatever the source.
    Tool(&'static str, String),
    Source(String),
}

/// Imports the source; what the converter said of it.
pub fn import(game: &Game, source: &Source, from: &From) -> Result<String, Failure> {
    let result = work(game, source, from);
    let _ = std::fs::remove_file(source.claim());
    result
}

fn work(game: &Game, source: &Source, from: &From) -> Result<String, Failure> {
    let links = match from {
        From::Blend => export(source)?,
        From::Exported { links } => links.clone(),
    };
    let converter = tools::converter(game).map_err(|error| Failure::Tool("converter", error))?;
    let done = run(Command::new(converter).arg("--blender").arg(game.list()).arg(&game.assets).arg("--only").arg(&source.source)).map_err(Failure::Source)?;
    if !done.ok {
        return Err(Failure::Source(format!("the converter failed:\n{}", done.tail(8))));
    }
    let mut lock = Lock::load(game);
    lock.record(game, source, &links).and_then(|()| lock.save(game)).map_err(Failure::Source)?;
    Ok(done.text.lines().find(|line| line.starts_with("converted ")).map(str::to_owned).unwrap_or_else(|| done.tail(1)))
}

/// Blender, without its window: the `.blend` -> the export; the `.blend` files it links.
fn export(source: &Source) -> Result<Vec<PathBuf>, Failure> {
    if !source.blend.is_file() {
        return Err(Failure::Source(format!("no {}", source.blend.display())));
    }
    let blender = tools::blender().map_err(|error| Failure::Tool("blender", error))?;
    // Its add-ons write the components into the export: they must be there, and this build's.
    crate::toolchain::prepare(&blender, &mut |_| {}).map_err(|error| Failure::Tool("blender", error))?;
    let script = tools::scripts().map_err(|error| Failure::Tool("scripts", error))?.join("export_glb.py");
    let done = run(Command::new(blender).args(["--background", "--python-exit-code", "1"]).arg(&source.blend).arg("--python").arg(script).arg("--").arg(&source.glb)).map_err(Failure::Source)?;
    if !done.ok || !done.text.lines().any(|line| line.starts_with("EXPORTED ")) {
        return Err(Failure::Source(format!("the export failed:\n{}", said(&done.text))));
    }
    Ok(done.text.lines().filter_map(|line| line.strip_prefix("LINK ")).map(|link| clean(std::path::Path::new(link.trim()))).collect())
}

/// What the script said, without Blender's own lines and the traceback.
fn said(output: &str) -> String {
    let noise = |line: &&str| {
        let timed = line.as_bytes().get(2) == Some(&b':') && line.chars().next().is_some_and(|first| first.is_ascii_digit());
        line.trim().is_empty() || timed || ["Blender ", "Read ", "Traceback", "  File ", "    ", "INFO", "LINK "].iter().any(|start| line.starts_with(start))
    };
    let lines: Vec<&str> = output.lines().filter(|line| !noise(line)).collect();
    lines[lines.len().saturating_sub(12)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_export_keeps_what_the_script_said() {
        let output = "00:00.328  blend            | Read blend: \"x.blend\"\nBlender 5.2.5 LTS (hash 5f)\nTraceback (most recent call last):\n  File \"a.py\", line 2\n    raise SystemExit(error)\nThe game's types changed; fix these components:\nCube: eng::Box has no trigger now\n\n";
        assert_eq!(said(output), "The game's types changed; fix these components:\nCube: eng::Box has no trigger now");
    }
}
