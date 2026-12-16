//! `fauri desktop`: the project's build for the machine this runs on (`project.ron`,
//! `desktop`), made in the project's `dist/`.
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
