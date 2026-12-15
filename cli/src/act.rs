//! `fauri run`, `fauri actions` and `fauri devices`: the project's own actions (`project.ron`) and the
//! Android devices connected.

use std::path::Path;

use fauri_session::bus::Client;
use fauri_session::{Game, Request, devices};

use crate::Args;

fn game(args: &Args) -> Result<Game, String> {
    Game::above(Path::new(args.value("--game").unwrap_or(".")))
}

/// Runs an action: through the session when one has the project (its window shows the job),
/// else here, with the program's output as it comes.
pub fn run(args: &Args) -> Result<bool, String> {
    let name = args.plain.first().ok_or("fauri run <action> [--game <folder>] [-- <further arguments>]")?;
    let game = game(args)?;
    let action = game.project.actions.iter().find(|action| &action.name == name).ok_or_else(|| format!("{} has no action \"{name}\": {}", game.project.name, names(&game)))?;
    if let Some(mut client) = Client::connect("fauri", &game.dir) {
        client.send(&Request::Run { action: name.clone(), args: args.rest.clone() }).map_err(|error| error.to_string())?;
        return crate::commands::through(&mut client);
    }
    let all: Vec<String> = action.args.iter().chain(&args.rest).cloned().collect();
    let status = fauri_session::tools::action(&action.program, &all, &game.dir).status().map_err(|error| format!("cannot start {}: {error}", action.program))?;
    Ok(status.success())
}

fn names(game: &Game) -> String {
    let names: Vec<&str> = game.project.actions.iter().map(|action| action.name.as_str()).collect();
    if names.is_empty() { "project.ron has no `actions`".to_owned() } else { names.join(", ") }
}

pub fn actions(args: &Args) -> Result<bool, String> {
    let game = game(args)?;
    for action in &game.project.actions {
        let after = if game.project.after_import.as_ref() == Some(&action.name) { "   (after an import, when switched on)" } else { "" };
        println!("{:<24} {} {}{after}", action.name, action.program, action.args.join(" "));
    }
    if game.project.actions.is_empty() {
        println!("{}", names(&game));
    }
    Ok(true)
}

pub fn devices(_: &Args) -> Result<bool, String> {
    let found = devices::list()?;
    for device in &found {
        println!("{:<24} {:<14} {}", device.serial, device.state, device.model);
    }
    if found.is_empty() {
        println!("no device: plug the headset in and allow USB debugging in it, or `adb connect <ip>:5555`");
    }
    Ok(found.iter().any(devices::Device::ready))
}
