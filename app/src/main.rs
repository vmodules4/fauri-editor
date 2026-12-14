//! The editor of every project, with no game's code (the hub, `eng-hub`, starts this one):
//!
//!   cargo run --manifest-path editor/Cargo.toml -p eng-editor-app -- --project <folder with project.ron>
//!
//! See `eng_editor` for the window and the command line.

// A built editor is started by a double click: no console window beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    match eng_editor::run_engine() {
        bevy_exit if bevy_exit.is_success() => std::process::ExitCode::SUCCESS,
        _ => std::process::ExitCode::FAILURE,
    }
}
