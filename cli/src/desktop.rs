//! `fauri desktop`: the project's build for the machine this runs on (`project.ron`,
//! `desktop`), made in the project's `dist/`. And `fauri update`: the hub's own newer version.
//!
//! * `build`: builds it; `--run`: and starts the game, with what follows `--`;
//! * `run`: starts the game built before.

use std::path::Path;

use fauri_session::{Game, desktop};

use crate::Args;

pub fn desktop(args: &Args) -> Result<bool, String> {
    let game = Game::above(Path::new(args.value("--game").unwrap_or(".")))?;
    match args.plain.first().map(String::as_str) {
        Some("build") => {
            let exe = desktop::build(&game, &mut |line| println!("{line}"))?;
            println!("built {}", exe.display());
            if args.flag("--run") {
                desktop::start(&game, &args.rest)?;
            }
            Ok(true)
        }
        Some("run") => {
            println!("started {}", desktop::start(&game, &args.rest)?.display());
            Ok(true)
        }
        _ => Err("fauri desktop build [--run] | run [--game <folder>] [-- <the game's arguments>]".to_owned()),
    }
}

/// `fauri update`: a newer hub from its releases, only the pieces that changed; `--check`
/// only says whether there is one.
pub fn update(args: &Args) -> Result<bool, String> {
    use fauri_session::update;
    let Some(now) = update::installed() else {
        println!("this hub was built from the sources: it is not updated from the releases");
        return Ok(true);
    };
    let Some(found) = update::check()? else {
        println!("{} is the newest", now.version);
        return Ok(true);
    };
    let pieces: Vec<&str> = found.changed.iter().map(|piece| piece.name.as_str()).collect();
    println!("{} -> {}: {} MB to download ({})", now.version, found.list.version, found.megabytes(), pieces.join(", "));
    if !args.flag("--check") {
        let mut last = String::new();
        update::apply(&found, &mut |step| {
            let line = match step {
                update::Step::Downloading { piece, .. } => format!("downloading {piece}..."),
                update::Step::Placing => "putting the new files in place...".to_owned(),
            };
            if line != last {
                println!("{line}");
                last = line;
            }
        })?;
        println!("{} is in place: it starts with the next launch", found.list.version);
    }
    Ok(true)
}
