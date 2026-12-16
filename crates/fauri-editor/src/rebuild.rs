//! Rebuild (F5): the editor's own package is built again by Cargo while the editor keeps
//! running, then the editor starts again on the same file and at the same camera - the way a
//! change in the game's code (a component, a system, a material's fields) gets into the editor.
//! Scenes, materials, textures and shaders need none of this: their files are watched.
//!
//! The package is the one that runs: the project's own (`types` in `project.ron`, in the
//! project's workspace) when this program links the game's code, else the editor's `fauri-editor-app`. A running executable cannot be written over, but it can be renamed: the
//! running one is moved aside (`<name>.old.exe`, or `.old1.exe`... while an older one still runs) and the new one takes its place - built there
//! by Cargo when the editor runs from the target folder, copied there when it runs from a built
//! hub's folder. A failed build puts the old one back and leaves the editor running; all of
//! Cargo's output is in `fauri-editor-rebuild.log` of the temp folder.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use bevy::prelude::*;
use fauri_editor_api::project;

use crate::Act;

const OWN_EDITOR: &str = "fauri-editor-app";

/// What to build and the executable it replaces.
#[derive(Resource, Clone)]
pub(crate) struct Plan {
    package: String,
    workspace: Option<PathBuf>,
    /// This editor's executable, as it was started.
    pub exe: PathBuf,
}

#[derive(Resource, Default)]
pub(crate) struct Rebuild {
    running: Option<Mutex<Receiver<News>>>,
    /// The toolbar's line about the build.
    pub status: Option<String>,
}

enum News {
    Line(String),
    Done(Result<(), String>),
}

impl Rebuild {
    /// A build goes on.
    pub(crate) fn busy(&self) -> bool {
        self.running.is_some()
    }
}

/// `own`: the game's package this program is (it links the game's code), if it is one.
pub(crate) fn plugin(app: &mut App, own: Option<&String>, dir: &Path, at_once: bool) {
    let (package, workspace) = match own {
        Some(package) => (package.clone(), project::workspace_of(dir)),
        None => (OWN_EDITOR.to_owned(), project::workspace_of(Path::new(env!("CARGO_MANIFEST_DIR")))),
    };
    let exe = std::env::current_exe().unwrap_or_default();
    // What the last rebuilds moved aside (one still running stays).
    for number in 0..ASIDES {
        let _ = std::fs::remove_file(aside(&exe, number));
    }
    app.insert_resource(Plan { package, workspace, exe }).init_resource::<Rebuild>().add_systems(Update, (start, follow));
    if at_once {
        app.add_systems(Startup, |mut acts: MessageWriter<Act>| {
            acts.write(Act::Rebuild);
        });
    }
}

/// How many moved-aside executables are looked at: more than one only while old ones still run.
const ASIDES: usize = 8;

/// `<name>.old.exe`, `<name>.old1.exe`, ...
fn aside(exe: &Path, number: usize) -> PathBuf {
    let number = if number == 0 { String::new() } else { number.to_string() };
    exe.with_extension(format!("old{number}{}", std::env::consts::EXE_SUFFIX))
}

/// A name to move the running executable to: the first that is not held by a running one.
fn free_aside(exe: &Path) -> PathBuf {
    (0..ASIDES)
        .map(|number| aside(exe, number))
        .find(|file| {
            let _ = std::fs::remove_file(file);
            !file.exists()
        })
        .unwrap_or_else(|| aside(exe, ASIDES))
}

fn start(mut acts: MessageReader<Act>, plan: Res<Plan>, mut rebuild: ResMut<Rebuild>) {
    if acts.read().filter(|act| **act == Act::Rebuild).count() == 0 || rebuild.running.is_some() {
        return;
    }
    let (send, news) = channel();
    let building = plan.clone();
    std::thread::spawn(move || {
        let done = work(&building, &send);
        let _ = send.send(News::Done(done));
    });
    rebuild.running = Some(Mutex::new(news));
    rebuild.status = Some(format!("building {}...", plan.package));
}

fn follow(mut rebuild: ResMut<Rebuild>, mut acts: MessageWriter<Act>) {
    let Some(news) = &rebuild.running else { return };
    let got: Vec<News> = news.lock().map(|news| news.try_iter().collect()).unwrap_or_default();
    for item in got {
        match item {
            News::Line(line) => rebuild.status = Some(format!("building: {line}")),
            News::Done(Ok(())) => {
                (rebuild.running, rebuild.status) = (None, Some("built, starting again".into()));
                acts.write(Act::Restart);
            }
            News::Done(Err(error)) => (rebuild.running, rebuild.status) = (None, Some(format!("BUILD FAILED: {error}"))),
        }
    }
}

/// Builds and puts the new executable where the running one is.
fn work(plan: &Plan, send: &Sender<News>) -> Result<(), String> {
    let workspace = plan.workspace.as_ref().ok_or("the editor's Cargo workspace is not on this machine")?;
    let (exe, old) = (&plan.exe, free_aside(&plan.exe));
    // Cargo writes over the running executable when the editor runs from the target folder.
    let in_target = exe.components().any(|part| part.as_os_str() == "target");
    if in_target {
        std::fs::rename(exe, &old).map_err(|error| format!("cannot move the running editor aside: {error}"))?;
    }
    let placed = cargo(plan, workspace, send).and_then(|built| {
        if same(&built, exe) && exe.is_file() {
            return Ok(());
        }
        if !in_target {
            std::fs::rename(exe, &old).map_err(|error| format!("cannot move the running editor aside: {error}"))?;
        }
        std::fs::copy(&built, exe).map(|_| ()).map_err(|error| format!("cannot copy {}: {error}", built.display()))
    });
    if placed.is_err() && !exe.is_file() {
        let _ = std::fs::rename(&old, exe);
    }
    placed
}

fn same(a: &Path, b: &Path) -> bool {
    a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a, b)| a == b) || a == b
}

/// `cargo build` of the package; the executable it made.
fn cargo(plan: &Plan, workspace: &Path, send: &Sender<News>) -> Result<PathBuf, String> {
    let mut command = Command::new("cargo");
    command.args(["build", "--message-format=json-render-diagnostics", "-p", &plan.package]).current_dir(workspace).stdout(Stdio::piped()).stderr(Stdio::piped());
    if !cfg!(debug_assertions) {
        // An editor is built often: no whole-program pass (the game's release profile has one).
        command.arg("--release").env("CARGO_PROFILE_RELEASE_LTO", "off").env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "16");
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    let mut child = command.spawn().map_err(|error| format!("cannot run cargo: {error}"))?;
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let lines = send.clone();
    let log_file = std::env::temp_dir().join("fauri-editor-rebuild.log");
    let errors = std::thread::spawn(move || {
        let mut log = std::fs::File::create(log_file).ok();
        let mut first_error = None;
        for line in stderr.into_iter().flat_map(|stderr| BufReader::new(stderr).lines().map_while(Result::ok)) {
            if let Some(log) = &mut log {
                let _ = writeln!(log, "{line}");
            }
            let line = line.trim().to_owned();
            if first_error.is_none() && line.starts_with("error") {
                first_error = Some(line.clone());
            }
            if !line.is_empty() {
                let _ = lines.send(News::Line(line));
            }
        }
        first_error
    });
    let built = stdout.into_iter().flat_map(|stdout| BufReader::new(stdout).lines().map_while(Result::ok)).filter_map(|line| executable(&line)).last();
    let first_error = errors.join().ok().flatten();
    let status = child.wait().map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(first_error.unwrap_or_else(|| status.to_string()));
    }
    built.ok_or_else(|| format!("{} made no executable", plan.package))
}

/// The executable a Cargo JSON message names.
fn executable(message: &str) -> Option<PathBuf> {
    let text = message.contains(r#""reason":"compiler-artifact""#).then(|| message.split_once(r#""executable":""#))??.1;
    let mut path = String::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => return Some(PathBuf::from(path)),
            '\\' => path.push(letters.next()?),
            _ => path.push(letter),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_executable_is_read_from_cargo_messages() {
        let message = r#"{"reason":"compiler-artifact","target":{"name":"editor"},"executable":"D:\\work\\target\\debug\\editor.exe","fresh":false}"#;
        assert_eq!(executable(message), Some(PathBuf::from(r"D:\work\target\debug\editor.exe")));
        assert_eq!(executable(r#"{"reason":"compiler-artifact","executable":null}"#), None);
        assert_eq!(executable(r#"{"reason":"build-finished","success":true}"#), None);
    }

    #[test]
    fn the_old_executable_is_named_beside() {
        assert_eq!(aside(Path::new("hub/editor.exe"), 0).file_name().unwrap().to_string_lossy(), format!("editor.old{}", std::env::consts::EXE_SUFFIX));
        assert_eq!(aside(Path::new("hub/editor.exe"), 2).file_name().unwrap().to_string_lossy(), format!("editor.old2{}", std::env::consts::EXE_SUFFIX));
    }
}
