//! The hub's projects: the ones added by hand (kept in the user's local app data,
//! `fauri-hub/projects.ron`) and the ones found under `--root`, and opening one: its editor is
//! started and the last line of its output is the status.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::{Receiver, Sender, channel};

use fauri_editor_api::{Project, project};
use fauri_editor_ui::Loc;
use fauri_editor_ui::words::text;

/// How many folders below the root projects are looked for.
const DEPTH: usize = 4;

pub struct Entry {
    pub dir: PathBuf,
    /// The project file, or why it cannot be read.
    pub project: Result<Project, String>,
}

/// Where the added projects are kept.
fn list_file() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(PathBuf::from)?;
    Some(fauri_session::tools::hub_folder(&base).join("projects.ron"))
}

/// Where the language picked for the hub and the editor is kept (`fauri_editor_ui::words`).
pub fn lang_file() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(PathBuf::from)?;
    Some(fauri_editor_ui::words::remembered_in(&fauri_session::tools::hub_folder(&base)))
}

/// The added projects' folders.
pub fn added() -> Vec<PathBuf> {
    list_file().and_then(|file| std::fs::read_to_string(file).ok()).and_then(|text| ron::from_str::<Vec<PathBuf>>(&text).ok()).unwrap_or_default()
}

pub fn save_added(dirs: &[PathBuf]) {
    let Some(file) = list_file() else { return };
    let _ = std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")));
    if let Ok(text) = ron::ser::to_string_pretty(dirs, ron::ser::PrettyConfig::default()) {
        let _ = std::fs::write(file, text);
    }
}

/// The added projects and the ones under `root`, each once, by name.
pub fn all(root: Option<&Path>, added: &[PathBuf]) -> Vec<Entry> {
    let mut dirs: Vec<PathBuf> = root.map(|root| project::discover(root, DEPTH)).unwrap_or_default();
    for dir in added {
        if !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    let mut entries: Vec<Entry> = dirs.into_iter().map(|dir| Entry { project: Project::load(&dir), dir }).collect();
    entries.sort_by_key(|entry| entry.project.as_ref().map(|project| project.name.to_lowercase()).unwrap_or_default());
    entries
}

/// The status line of the list.
pub fn count(entries: &[Entry], root: Option<&Path>) -> String {
    match (entries.len(), root) {
        (0, None) => fauri_editor_ui::tr("status-no-projects"),
        (count, None) => text(&Loc::new("status-projects").with("count", count as f64)),
        (count, Some(root)) => text(&Loc::new("status-projects-under").with("count", count as f64).with("dir", root.display().to_string())),
    }
}

/// What a running editor says: a line of its output, or that it ended.
pub enum News {
    Line(String),
    Ended(String),
}

/// Starts the project's editor (`fauri_session::tools::editor`: the executable built beside the
/// hub, else Cargo builds and runs the package) with these further arguments; its news come
/// on the returned channel.
pub fn open(entry: &Entry, args: &[String]) -> Result<Receiver<News>, String> {
    let mut command = fauri_session::tools::editor(&fauri_session::Game::open(&entry.dir)?)?;
    let mut child = command
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start the editor: {error}"))?;
    let (send, news) = channel();
    let stderr = child.stderr.take();
    std::thread::spawn(move || {
        if let Some(stderr) = stderr {
            forward(BufReader::new(stderr), &send);
        }
        let end = child.wait().map_or_else(|error| error.to_string(), |status| status.to_string());
        let _ = send.send(News::Ended(end));
    });
    Ok(news)
}

/// Cargo's and the editor's lines, without colour codes.
fn forward(reader: impl BufRead, send: &Sender<News>) {
    for line in reader.lines().map_while(Result::ok) {
        let mut clean = String::new();
        let mut escape = false;
        for character in line.chars() {
            match (escape, character) {
                (_, '\u{1b}') => escape = true,
                (true, 'm') => escape = false,
                (true, _) => {}
                (false, character) => clean.push(character),
            }
        }
        if !clean.trim().is_empty() && send.send(News::Line(clean.trim().to_owned())).is_err() {
            return;
        }
    }
}
