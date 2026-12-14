//! `eng`: a project's session from the command line.
//!
//! ```text
//! eng import [<file.blend>] [--force] [--exported [--link <file.blend>]...] [--push] [--game <folder>]
//! eng check [<game folder>] [--editor <the game's editor executable>] [--no-types]
//! eng status [<game folder>]
//! eng sources [<file or folder of the game>] [--json]
//! eng report <file.blend> [<problem>]
//! eng serve <game folder>...
//! eng set blender <blender executable>
//! ```
//!
//! * `import`: a `.blend` (or with none every stale source, `--force`: every source) -> the
//!   game's assets. `--exported`: the caller has written the export itself (Blender's add-on
//!   on save, with the files the `.blend` links). `--push`: then send the changed assets to
//!   the headset (the game's `push-quest.ps1`).
//! * `check`: is what git holds what the code and the sources make; exit 1 when not.
//! * `status`: the session's jobs and problems, or without one the stale sources.
//! * `report`: a problem Blender's add-on found with the file itself (no text: solved).
//! * `serve`: the session without the hub's window, until it is stopped.
//!
//! With a hub (or `eng serve`) running on the project, `import`, `status` and `report` go
//! through it - its window shows the job and the problem; without one `import` does the work
//! itself. The game is the project above the file, the folder given, or the current folder.

mod commands;
mod serve;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use eng_session::Game;

/// The arguments after the command: the plain ones, the flags, and the options with a value.
pub struct Args {
    pub plain: Vec<String>,
    flags: Vec<String>,
    values: Vec<(String, String)>,
}

impl Args {
    fn parse(args: impl IntoIterator<Item = String>, with_value: &[&str]) -> Result<Self, String> {
        let mut parsed = Self { plain: Vec::new(), flags: Vec::new(), values: Vec::new() };
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if with_value.contains(&arg.as_str()) {
                parsed.values.push((arg.clone(), args.next().ok_or(format!("{arg} needs a value"))?));
            } else if arg.starts_with("--") {
                parsed.flags.push(arg);
            } else {
                parsed.plain.push(arg);
            }
        }
        Ok(parsed)
    }

    pub fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|flag| flag == name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    pub fn all(&self, name: &str) -> Vec<PathBuf> {
        self.values.iter().filter(|(key, _)| key == name).map(|(_, value)| PathBuf::from(value)).collect()
    }

    /// The game: `--game`, the project above the first plain argument, or above this folder.
    pub fn game(&self) -> Result<Game, String> {
        let at = self.value("--game").or(self.plain.first().map(String::as_str)).unwrap_or(".");
        Game::above(Path::new(at))
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let parsed = match Args::parse(args, &["--game", "--link", "--editor"]) {
        Ok(parsed) => parsed,
        Err(error) => return fail(&error),
    };
    let done = match command.as_str() {
        "import" => commands::import(&parsed),
        "check" => commands::check(&parsed),
        "status" => commands::status(&parsed),
        "sources" => commands::sources(&parsed),
        "report" => commands::report(&parsed),
        "serve" => serve::serve(&parsed),
        "set" => commands::set(&parsed),
        _ => Err("usage: eng import | check | status | sources | report | serve | set  (see editor/README.md)".to_owned()),
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => fail(&error),
    }
}

fn fail(error: &str) -> ExitCode {
    eprintln!("{error}");
    ExitCode::from(2)
}
