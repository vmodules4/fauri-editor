//! One source -> the game's assets: Blender exports the `.blend` without its window
//! (`export_glb.py`), the converter turns the export into scenes, meshes and materials, and
//! `import.lock` records what they were made of and which files they are (a file the source no
//! longer makes is deleted). When Blender's add-on has exported the file itself (a person saved
//! it), only the converter runs.
//!
//! The add-on holds a claim file beside the export from the save until it has asked for the
//! import, so the session does not start a second Blender on a file that is being exported.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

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
    let mut lock = Lock::load(game);
    // A source whose .blend is gone makes nothing any more: its files go (unless the list
    // cannot be read now, or lacks this very source - then nothing is taken for gone).
    let known = crate::sources::list(game).ok().filter(|all| all.iter().any(|one| one.source == source.source));
    let mut gone = known.as_ref().map(|all| lock.forget(all)).unwrap_or_default();
    // The files the other sources make, which this one must not make differently - those of a
    // source whose .blend changed since it was imported left out: they are what it made before,
    // its next import makes them anew (two files changed together, a material they share
    // changed in both, must be importable one after the other).
    let stale: Vec<&str> = known.iter().flatten().filter(|other| other.source != source.source && !lock.fresh(game, other)).map(|other| other.source.as_str()).collect();
    let others = std::env::temp_dir().join(format!("fauri-others-{}-{}.txt", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let listed: String = lock.others(&source.source).iter().filter(|(_, other)| !stale.contains(&other.as_str())).map(|(file, other)| format!("{file}\t{other}\n")).collect();
    std::fs::write(&others, listed).map_err(|error| Failure::Source(format!("{}: {error}", others.display())))?;
    let done = run(Command::new(converter).arg("--blender").arg(game.list()).arg(&game.assets).arg("--only").arg(&source.source).arg("--others").arg(&others));
    let _ = std::fs::remove_file(&others);
    let done = done.map_err(Failure::Source)?;
    if !done.ok {
        return Err(Failure::Source(format!("the converter failed:\n{}", done.tail(8))));
    }
    let made = done.text.lines().filter_map(|line| line.strip_prefix("MADE ")).map(|file| file.trim().to_owned()).collect();
    gone.extend(lock.record(game, source, &links, made).map_err(Failure::Source)?);
    for file in &gone {
        let path = game.assets.join(file);
        let _ = std::fs::remove_file(&path);
        // A folder of its own (a mesh's) goes with its last file.
        let _ = path.parent().map(std::fs::remove_dir);
    }
    lock.save(game).map_err(Failure::Source)?;
    let removed = if gone.is_empty() { String::new() } else { format!(" ({} files no longer made removed)", gone.len()) };    Ok(done.text.lines().find(|line| line.starts_with("converted ")).map(|line| format!("{line}{removed}")).unwrap_or_else(|| done.tail(1)))
}

/// Tells apart the lists of other sources' files this process writes (with its id: another's).
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Blender, without its window: the `.blend` -> the export; the `.blend` files it links.
fn export(source: &Source) -> Result<Vec<PathBuf>, Failure> {
    if !source.blend.is_file() {
        return Err(Failure::Source(format!("no {}", source.blend.display())));
    }
    let blender = tools::blender().map_err(|error| Failure::Tool("blender", error))?;
    // Its add-ons write the components into the export: they must be there, and this build's.
    crate::toolchain::prepare(&blender, &mut |_| {}).map_err(|error| Failure::Tool("blender", error))?;
    let script = tools::scripts().map_err(|error| Failure::Tool("scripts", error))?.join("export_glb.py");
    let done = run(tools::blender_command(&blender).args(["--background", "--python-exit-code", "1"]).arg(&source.blend).arg("--python").arg(script).arg("--").arg(&source.glb)).map_err(Failure::Source)?;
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
        let output = "00:00.328  blend            | Read blend: \"x.blend\"\nBlender 5.2.5 LTS (hash 5f)\nTraceback (most recent call last):\n  File \"a.py\", line 2\n    raise SystemExit(error)\nThe game's types changed; fix these components:\nCube: fauri::Box has no trigger now\n\n";
        assert_eq!(said(output), "The game's types changed; fix these components:\nCube: fauri::Box has no trigger now");
    }
}
