//! Is what git holds what the game's code and its sources make (`fauri check`):
//!
//! 1. `registry.json`: the program that knows the game's types (`tools::types_writer`) writes
//!    them again (`--registry`); the file must already be that;
//! 2. every source is exported by Blender without its window - a component whose type or field
//!    the game no longer has stops here - and converted;
//! 3. the assets and `import.lock` must then be as git has them (a `.blend` committed without
//!    its converted files, or a converter change not run over the sources);
//! 4. the translated texts must have no errors (`fauri loc check`, see [`crate::texts`]).
//!
//! The assets folder must have no uncommitted changes when it starts. What the check changes
//! stays in the working tree: commit it, or `git checkout` it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::game::Game;
use crate::import::{Failure, From, import};
use crate::run::run;
use crate::{lock, sources, tools};

const REGISTRY: &str = "registry.json";

/// How the types file is checked against the code.
pub enum Types {
    Skip,
    /// With the program that writes them: that executable, or the one `tools::types_writer`
    /// names (Cargo builds it when it is not built).
    Editor(Option<PathBuf>),
}

/// The problems found (none: all is as git has it and the texts are right) and how many
/// sources were imported.
pub fn check(game: &Game, types: &Types, say: &mut dyn FnMut(String)) -> (usize, Vec<String>) {
    let (imported, mut problems) = assets(game, types, say);
    problems.extend(crate::texts::check(game, say));
    (imported, problems)
}

fn assets(game: &Game, types: &Types, say: &mut dyn FnMut(String)) -> (usize, Vec<String>) {
    let assets = game.relative(&game.assets);
    match changed(game, &[&assets]) {
        Ok(dirty) if dirty.is_empty() => {}
        Ok(dirty) => return (0, vec![format!("uncommitted changes in the way (commit or stash them first):\n{}", shown(&dirty))]),
        Err(error) => return (0, vec![error]),
    }
    let mut problems: Vec<String> = game.engine_problem().into_iter().collect();
    match types {
        Types::Skip => say(format!("{REGISTRY} is not checked against the code")),
        Types::Editor(editor) => {
            say(format!("{REGISTRY}: writing the game's types again"));
            problems.extend(registry(game, editor.as_deref()).err());
        }
    }
    let sources = match sources::list(game) {
        Ok(sources) => sources,
        Err(error) => return (0, vec![error]),
    };
    let mut imported = 0;
    for source in &sources {
        say(format!("import {}", game.relative(&source.blend)));
        match import(game, source, &From::Blend) {
            Ok(_) => imported += 1,
            Err(Failure::Tool(_, text)) => return (imported, vec![text]),
            Err(Failure::Source(text)) => problems.push(format!("{}: {}", game.relative(&source.blend), text.replace('\n', "\n    "))),
        }
    }
    if problems.is_empty() {
        match changed(game, &[&assets, lock::FILE]) {
            Ok(files) if files.is_empty() => {}
            Ok(files) => problems.push(format!("{} files differ from git (commit them with their .blend):\n{}", files.len(), shown(&files))),
            Err(error) => problems.push(error),
        }
    }
    (imported, problems)
}

fn shown(files: &[String]) -> String {
    let more = if files.len() > 15 { format!("\n    ... and {} more", files.len() - 15) } else { String::new() };
    format!("    {}{more}", files.iter().take(15).cloned().collect::<Vec<_>>().join("\n    "))
}

/// The files below `paths` that differ from git's index by content, and the new ones.
fn changed(game: &Game, paths: &[&str]) -> Result<Vec<String>, String> {
    let git = |args: &[&str]| -> Result<Vec<String>, String> {
        let done = run(Command::new("git").arg("-C").arg(&game.dir).args(args).arg("--").args(paths))?;
        if !done.ok {
            return Err(format!("git failed:\n{}", done.tail(4)));
        }
        Ok(done.text.lines().filter(|line| !line.starts_with("warning:") && !line.trim().is_empty()).map(str::to_owned).collect())
    };
    let mut files = git(&["diff", "--name-only"])?;
    files.extend(git(&["ls-files", "--others", "--exclude-standard"])?);
    Ok(files)
}

fn registry(game: &Game, editor: Option<&Path>) -> Result<(), String> {
    let file = game.dir.join(REGISTRY);
    let read = || std::fs::read(&file).unwrap_or_default();
    let before = read();
    let mut command = match editor {
        Some(editor) => {
            let mut command = Command::new(editor);
            command.arg("--project").arg(&game.dir);
            command
        }
        None => tools::types_writer(game)?,
    };
    let done = run(command.args(["--registry", "--background", "--mute"]))?;
    if !done.ok {
        return Err(format!("the --registry run failed:\n{}", done.tail(6)));
    }
    if read() != before {
        return Err(format!("{REGISTRY} was behind the game's code: commit the one just written"));
    }
    match changed(game, &[REGISTRY])? {
        files if files.is_empty() => Ok(()),
        _ => Err(format!("{REGISTRY} is not committed")),
    }
}
