//! `fauri`: a project's session from the command line.
//!
//! ```text
//! fauri import [<file.blend>] [--force] [--exported [--link <file.blend>]...] [--push] [--game <folder>]
//! fauri check [<game folder>] [--editor <the executable that writes the game's types>] [--no-types]
//! fauri status [<game folder>]
//! fauri sources [<file or folder of the game>] [--json]
//! fauri new game <folder> [--name <title>]
//! fauri new scene|prefab <name> [--game <folder>] [--open]
//! fauri open <file.blend>
//! fauri tools [install [compiler]]
//! fauri run <action> [--game <folder>] [-- <further arguments>]
//! fauri actions [--game <folder>]
//! fauri devices
//! fauri android build | push | bench | list [<build>] [...]   (see android.rs)
//! fauri desktop build [--run] | run [--game <folder>] [-- <the game's arguments>]
//! fauri check-names [--game <folder>]
//! fauri loc check | stats | extract | fonts | init | add | mark | export | import | pull | convert ... (see loc.rs)
//! fauri edit <asset path> [<object id>...] [--game <folder>]
//! fauri say <topic> <json> [--game <folder>]
//! fauri report <file.blend> [<problem>]
//! fauri serve <game folder>...
//! fauri set blender <blender executable> | auto
//! fauri set after-import on | off [--game <folder>]
//! fauri set updates ask | auto | off
//! fauri update [--check]
//! fauri <other> ...      the program fauri-<other> beside fauri or on the PATH (a plugin's)
//! ```
//!
//! * `import`: a `.blend` (or with none every stale source, `--force`: every source) -> the
//!   game's assets. `--exported`: the caller has written the export itself (Blender's add-on
//!   on save, with the files the `.blend` links). `--push`: then run the project's
//!   `after_import` action (send the changed assets to a headset).
//! * `check`: is what git holds what the code and the sources make, and are the translated
//!   texts without errors (`fauri loc check`); exit 1 when not.
//! * `loc`: the game's translated texts: checks, progress, keys from code, languages, fonts.
//! * `status`: the session's jobs and problems, or without one the stale sources.
//! * `new game`: a folder with a small game for a PC and a Quest, ready for `cargo run`.
//! * `new`: a scene (`art/scenes/<name>.blend`) or a prefab (`art/prefabs/<name>.blend`) from
//!   the engine's template, imported at once; `--open`: then opened in Blender.
//! * `open`: the file in Blender, and its scene in the project's open editor.
//! * `tools`: where the programs are and which Blenders the machine has; `install`: download
//!   the hub's own Blender; `install compiler`: its own Rust, for a machine without one.
//!   `set blender`: use that Blender (new enough): only the add-ons go into it.
//! * `desktop`: the game built for this machine as a folder in `dist/` that runs without
//!   Cargo (`project.ron`, `desktop`); `--run` and `run` start it.
//! * `run`: one of the project's own actions (`project.ron`: play, build, send to a headset),
//!   `actions` lists them; `devices`: the Android devices connected (adb).
//! * `edit`: the asset's source in Blender with those objects selected (a Blender that has it
//!   open selects them, else one is started), as Enter in the editor does.
//! * `say`: a word to the project's windows (`fauri say open '{"file": "scenes/room.bsn"}'`: the
//!   open editor shows that file).
//! * `report`: a problem Blender's add-on found with the file itself (no text: solved).
//! * `serve`: the session without the hub's window, until it is stopped.
//!
//! With a hub (or `fauri serve`) running on the project, `import`, `status` and `report` go
//! through it - its window shows the job and the problem; without one `import` does the work
//! itself. The game is the project above the file, the folder given, or the current folder.

mod act;
mod android;
mod desktop;
mod external;
mod loc;
mod loc_pack;
mod loc_tables;
mod commands;
mod make;
mod names;
mod serve;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fauri_session::Game;

/// The arguments after the command: the plain ones, the flags, and the options with a value.
pub struct Args {
    pub plain: Vec<String>,
    /// What follows a lone `--`, as it is.
    pub rest: Vec<String>,
    flags: Vec<String>,
    values: Vec<(String, String)>,
}

impl Args {
    fn parse(args: impl IntoIterator<Item = String>, with_value: &[&str]) -> Result<Self, String> {
        let mut parsed = Self { plain: Vec::new(), rest: Vec::new(), flags: Vec::new(), values: Vec::new() };
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if arg == "--" {
                parsed.rest = args.collect();
                break;
            } else if with_value.contains(&arg.as_str()) {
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

/// The commands of this program; another one is a plugin's (`external.rs`).
const COMMANDS: [&str; 20] = ["import", "check", "loc", "status", "sources", "report", "new", "open", "tools", "say", "run", "actions", "devices", "android", "desktop", "update", "check-names", "edit", "serve", "set"];

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    if !COMMANDS.contains(&command.as_str()) {
        if let Some(program) = external::find(&command) {
            return external::run(&program, args.collect());
        }
    }
    let parsed = match Args::parse(args, &["--game", "--name", "--link", "--editor", "--abi", "--since", "--device", "--flags", "--seconds", "--write", "--key", "--to", "--out", "--lang", "--version"]) {
        Ok(parsed) => parsed,
        Err(error) => return fail(&error),
    };
    let done = match command.as_str() {
        "import" => commands::import(&parsed),
        "check" => commands::check(&parsed),
        "loc" => loc::loc(&parsed),
        "status" => commands::status(&parsed),
        "sources" => commands::sources(&parsed),
        "report" => commands::report(&parsed),
        "new" => make::new(&parsed),
        "open" => make::open(&parsed),
        "tools" => make::tools(&parsed),
        "say" => make::say(&parsed),
        "run" => act::run(&parsed),
        "actions" => act::actions(&parsed),
        "devices" => act::devices(&parsed),
        "android" => android::android(&parsed),
        "desktop" => desktop::desktop(&parsed),
        "update" => desktop::update(&parsed),
        "check-names" => names::check_names(&parsed),
        "edit" => make::edit(&parsed),
        "serve" => serve::serve(&parsed),
        "set" => commands::set(&parsed),
        _ => Err(format!("usage: fauri {}  (see editor/README.md), or a plugin's command (fauri-<command> beside fauri)", COMMANDS.join(" | "))),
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
