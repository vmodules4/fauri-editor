//! `fauri new`, `fauri open` and `fauri tools`: making a scene or prefab, opening a file in Blender,
//! and the programs the session runs.

use std::path::Path;

use fauri_session::bus::Client;
use fauri_session::create::Kind;
use fauri_session::game::{clean, same};
use fauri_session::import::{Failure, From};
use fauri_session::{Game, Request, Topic, create, import, launch, sources, template, toolchain, tools};
use serde_json::json;

use crate::Args;

pub fn new(args: &Args) -> Result<bool, String> {
    let (kind, name) = match args.plain.as_slice() {
        [kind, folder] if kind == "game" => return new_game(Path::new(folder), args.value("--name")),
        [kind, name] if kind == "scene" => (Kind::Scene, name),
        [kind, name] if kind == "prefab" => (Kind::Prefab, name),
        _ => return Err("fauri new game <folder> [--name <title>]\nfauri new scene|prefab <name> [--game <folder>] [--open]".to_owned()),
    };
    let game = Game::above(Path::new(args.value("--game").unwrap_or(".")))?;
    let blend = create::place(&game, kind, name)?;
    let ok = match Client::connect("fauri", &game.dir) {
        Some(mut client) => {
            client.send(&Request::New { kind, name: name.clone() }).map_err(|error| error.to_string())?;
            crate::commands::through(&mut client)?
        }
        None => {
            create::create(&game, kind, name)?;
            let source = sources::list(&game)?.into_iter().find(|source| same(&source.blend, &blend)).ok_or("the import list does not take the new file as a source")?;
            match import::import(&game, &source, &From::Blend) {
                Ok(text) => println!("{text}"),
                Err(Failure::Tool(_, text) | Failure::Source(text)) => return Err(text),
            }
            true
        }
    };
    println!("{}", game.relative(&blend));
    if ok && args.flag("--open") {
        launch::blender(&blend, None)?;
    }
    Ok(ok)
}

/// A new game in `folder`, ready for `cargo run`.
fn new_game(folder: &Path, title: Option<&str>) -> Result<bool, String> {
    let game = template::write(folder, title)?;
    println!("{}: {}", game.project.name, game.dir.display());
    // Without the types the game still runs; only Blender's add-on needs them.
    let typed = template::types(&game);
    if let Err(error) = &typed {
        eprintln!("{error}\n`fauri check` in the game's folder writes them later");
    }
    println!("cd {} && cargo run", folder.display());
    Ok(typed.is_ok())
}

/// Opens a `.blend` in Blender and, when an editor is open on the project, its scene there.
pub fn open(args: &Args) -> Result<bool, String> {
    let blend = clean(Path::new(args.plain.first().ok_or("fauri open <file.blend>")?));
    if !blend.is_file() {
        return Err(format!("no {}", blend.display()));
    }
    let game = Game::above(&blend)?;
    if let (Some(mut client), Some(source)) = (Client::connect("fauri", &game.dir), sources::list(&game)?.into_iter().find(|source| same(&source.blend, &blend))) {
        client.send(&Request::Say(Topic::Open { file: source.target })).map_err(|error| error.to_string())?;
        client.send(&Request::Status).map_err(|error| error.to_string())?;
        while !matches!(client.event(), Some(fauri_session::Event::Status { .. }) | None) {}
    }
    launch::blender(&blend, None)?;
    Ok(true)
}

/// Asks the session to show objects of an asset's source in Blender, as the editor's Enter does.
pub fn edit(args: &Args) -> Result<bool, String> {
    let [file, ids @ ..] = args.plain.as_slice() else { return Err("fauri edit <asset path> [<object id>...] [--game <folder>]".to_owned()) };
    let game = Game::above(Path::new(args.value("--game").unwrap_or(".")))?;
    let mut client = Client::connect("fauri", &game.dir).ok_or("no session runs on this project (open it in the hub, or `fauri serve`)")?;
    client.send(&Request::Edit { file: file.replace('\\', "/"), ids: ids.to_vec() }).map_err(|error| error.to_string())?;
    client.send(&Request::Status).map_err(|error| error.to_string())?;
    loop {
        match client.event() {
            Some(fauri_session::Event::Refused { why }) => return Err(why),
            Some(fauri_session::Event::Status { .. }) | None => return Ok(true),
            _ => {}
        }
    }
}

/// Says something to the project's other clients, as they say it to each other.
pub fn say(args: &Args) -> Result<bool, String> {
    let [topic, data] = args.plain.as_slice() else { return Err("fauri say <topic> <json> [--game <folder>]".to_owned()) };
    let data: serde_json::Value = serde_json::from_str(data).map_err(|error| format!("{data}: {error}"))?;
    // Read as the session reads it: a topic it does not know, or a field missing, stops here.
    let said: Topic = serde_json::from_value(json!({ "topic": topic, "data": data })).map_err(|error| format!("{topic} {data}: {error}"))?;
    let game = Game::above(Path::new(args.value("--game").unwrap_or(".")))?;
    let mut client = Client::connect("fauri", &game.dir).ok_or("no session runs on this project (open it in the hub, or `fauri serve`)")?;
    client.send(&Request::Say(said)).map_err(|error| error.to_string())?;
    client.send(&Request::Status).map_err(|error| error.to_string())?;
    while !matches!(client.event(), Some(fauri_session::Event::Status { .. }) | None) {}
    Ok(true)
}

/// Where the programs are and which Blenders the machine has; `install`: the hub's own
/// Blender, with the add-ons.
pub fn tools(args: &Args) -> Result<bool, String> {
    match args.plain.first().map(String::as_str) {
        Some("install") if args.plain.get(1).is_some_and(|what| what == "compiler") => {
            fauri_session::compiler::install(&mut fauri_session::step::print())?;
            println!("{}", fauri_session::compiler::line());
            Ok(true)
        }
        Some("install") => {
            let blender = toolchain::install(&mut fauri_session::step::print())?;
            println!("Blender is ready: {}", blender.display());
            Ok(true)
        }
        Some(other) => Err(format!("fauri tools [install]: not {other}")),
        None => {
            let game = Game::above(Path::new(args.value("--game").unwrap_or("."))).ok();
            let show = |name: &str, found: Result<std::path::PathBuf, String>| match found {
                Ok(file) => println!("{name:<10} {}", file.display()),
                Err(error) => println!("{name:<10} - {error}"),
            };
            show("blender", tools::blender());
            let used = tools::blender().ok();
            for found in fauri_session::blenders::find() {
                let note = match (used.as_ref().is_some_and(|used| same(used, &found.exe)), found.fits()) {
                    (true, _) if toolchain::prepared(&found.exe) => "in use, add-ons ready".to_owned(),
                    (true, _) => "in use, add-ons not set up yet".to_owned(),
                    (false, true) => "fits: `fauri set blender <file>` uses it".to_owned(),
                    (false, false) => format!("too old or unknown: {} is needed", fauri_session::blenders::wanted()),
                };
                println!("           {} ({}) {}  - {note}", found.name(), found.from, found.exe.display());
            }
            println!("compiler   {}", fauri_session::compiler::line());
            show("fauri", tools::fauri());
            show("scripts", tools::scripts());
            match &game {
                Some(game) => show("converter", tools::converter(game)),
                None => println!("converter  (looked for from a project: --game <folder>)"),
            }
            Ok(tools::blender().is_ok())
        }
    }
}
