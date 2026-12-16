//! A project's build for the machine it is built on (`project.ron`, `desktop`): the game as a
//! folder that runs without Cargo - its executable, its assets, what the executable needs
//! beside it - in the project's `dist/<name>-<system>`. Built by the compiler in use
//! (`compiler`) with the project's release profile, as the game is shipped.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use fauri_editor_api::desktop::DesktopBuild;

use crate::game::Game;
use crate::{compiler, run};

const EXE: &str = std::env::consts::EXE_SUFFIX;

fn build_of(game: &Game) -> Result<&DesktopBuild, String> {
    game.project.desktop.as_ref().ok_or_else(|| format!("{} names no desktop build: add `desktop: Some((package: \"<its package>\"))` to its project.ron", game.project.name))
}

/// The folder the build is made in.
pub fn folder(game: &Game) -> Result<PathBuf, String> {
    Ok(game.dir.join("dist").join(format!("{}-{}", build_of(game)?.title(&game.project.name), fauri_editor_api::desktop::system())))
}

/// The built game's executable, built or not.
pub fn executable(game: &Game) -> Result<PathBuf, String> {
    Ok(folder(game)?.join(format!("{}{EXE}", build_of(game)?.title(&game.project.name))))
}

/// The executables a Cargo build made, from its messages (`--message-format=json`): name, file.
fn built(messages: &str) -> Vec<(String, PathBuf)> {
    let artifact = |line: &str| {
        let message: serde_json::Value = serde_json::from_str(line).ok()?;
        let is_bin = message["target"]["kind"].as_array()?.iter().any(|kind| kind == "bin");
        (message["reason"] == "compiler-artifact" && is_bin).then(|| Some((message["target"]["name"].as_str()?.to_owned(), PathBuf::from(message["executable"].as_str()?))))?
    };
    messages.lines().filter_map(artifact).collect()
}

/// Copies what is new or changed in `from` to `to` (by size and time); how many files.
fn sync(from: &Path, to: &Path) -> Result<usize, String> {
    let fail = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    std::fs::create_dir_all(to).map_err(|error| fail(to, error))?;
    let mut copied = 0;
    for item in std::fs::read_dir(from).map_err(|error| fail(from, error))?.flatten() {
        let (source, target) = (item.path(), to.join(item.file_name()));
        if source.is_dir() {
            copied += sync(&source, &target)?;
            continue;
        }
        let stamp = |file: &Path| std::fs::metadata(file).ok().map(|meta| (meta.len(), meta.modified().ok()));
        let same = matches!((stamp(&source), stamp(&target)), (Some((size, made)), Some((other, copy))) if size == other && copy >= made);
        if !same {
            std::fs::copy(&source, &target).map_err(|error| fail(&target, error))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Builds the project's desktop build; the game's executable in its folder.
pub fn build(game: &Game, say: &mut dyn FnMut(String)) -> Result<PathBuf, String> {
    let desktop = build_of(game)?;
    if let Some(lacks) = compiler::lacks() {
        return Err(format!("the game cannot be built yet: {lacks}"));
    }
    let mut cargo = compiler::cargo(&game.dir)?;
    cargo.args(["build", "--release", "--message-format=json-render-diagnostics", "-p", &desktop.package]).current_dir(&game.dir).env("CARGO_TERM_COLOR", "never");
    if let Some(workspace) = &desktop.workspace {
        cargo.arg("--manifest-path").arg(game.dir.join(workspace));
    }
    run::quiet(&mut cargo);
    let mut child = cargo.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|error| format!("cannot start cargo: {error}"))?;
    let mut out = child.stdout.take().ok_or("cargo has no output")?;
    let messages = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        text
    });
    // What Cargo says as it goes is the job's line; the last of it explains a failure.
    let mut last: Vec<String> = Vec::new();
    for line in BufReader::new(child.stderr.take().ok_or("cargo has no output")?).lines().map_while(Result::ok) {
        let line = run::plain(line.trim());
        if !line.is_empty() {
            say(line.clone());
            last.push(line);
            last.drain(..last.len().saturating_sub(30));
        }
    }
    let ok = child.wait().map_err(|error| error.to_string())?.success();
    let messages = messages.join().unwrap_or_default();
    if !ok {
        return Err(format!("the build failed:\n{}", last.join("\n")));
    }
    let found = built(&messages);
    let (_, made) = found.iter().find(|(name, _)| name == &desktop.package).or(found.first()).ok_or_else(|| format!("{} builds no executable", desktop.package))?;
    let (folder, exe) = (folder(game)?, executable(game)?);
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    std::fs::copy(made, &exe).map_err(|error| format!("{}: {error} (is the game still running?)", exe.display()))?;
    say("copying the assets...".to_owned());
    let copied = sync(&game.assets, &folder.join("assets"))?;
    let beside = compiler::runtime().into_iter().chain(desktop.include.iter().map(|file| game.dir.join(file)));
    for file in beside {
        let name = file.file_name().ok_or_else(|| format!("{} is no file", file.display()))?;
        if file.is_dir() {
            sync(&file, &folder.join(name))?;
        } else {
            std::fs::copy(&file, folder.join(name)).map_err(|error| format!("{}: {error}", file.display()))?;
        }
    }
    say(format!("{copied} asset files copied"));
    Ok(exe)
}

/// Starts the built game with `args`, as a window of its own that outlives the job.
pub fn start(game: &Game, args: &[String]) -> Result<PathBuf, String> {
    let exe = executable(game)?;
    if !exe.is_file() {
        return Err(format!("{} is not built yet", exe.display()));
    }
    let mut command = std::process::Command::new(&exe);
    command.args(args).current_dir(folder(game)?).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(|_| exe.clone()).map_err(|error| format!("cannot start {}: {error}", exe.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_executables_are_read_from_cargos_messages() {
        let messages = concat!(
            r#"{"reason":"compiler-artifact","target":{"kind":["lib"],"name":"game"},"executable":null}"#, "\n",
            r#"{"reason":"compiler-artifact","target":{"kind":["custom-build"],"name":"build-script-build"},"executable":null}"#, "\n",
            "warning: not json\n",
            r#"{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"my-game"},"executable":"/t/release/my-game"}"#, "\n",
            r#"{"reason":"build-finished","success":true}"#, "\n",
        );
        assert_eq!(built(messages), vec![("my-game".to_owned(), PathBuf::from("/t/release/my-game"))]);
    }

    #[test]
    fn only_what_changed_is_copied() {
        let base = std::env::temp_dir().join(format!("fauri-desktop-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("from/scenes")).unwrap();
        std::fs::write(base.join("from/a.txt"), "a").unwrap();
        std::fs::write(base.join("from/scenes/b.txt"), "b").unwrap();
        assert_eq!(sync(&base.join("from"), &base.join("to")).unwrap(), 2);
        assert_eq!(sync(&base.join("from"), &base.join("to")).unwrap(), 0);
        std::fs::write(base.join("from/scenes/b.txt"), "longer").unwrap();
        assert_eq!(sync(&base.join("from"), &base.join("to")).unwrap(), 1);
        assert_eq!(std::fs::read_to_string(base.join("to/scenes/b.txt")).unwrap(), "longer");
        std::fs::remove_dir_all(&base).unwrap();
    }
}
