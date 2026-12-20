//! `fauri android`: the project's Android builds (`project.ron`, `android`).
//!
//! ```text
//! fauri android build [<name>] [--fast | --debug] [--install] [--abi arm64-v8a|x86_64]
//! fauri android push [<name>] [--all] [--since <git ref>] [--device <serial or ip:port>] [--restart] [--clear]
//! fauri android bench [<name>] [--flags <flags>] [--seconds <n>] [--device <...>]
//! fauri android list
//! ```
//!
//! `<name>`: one of the project's builds, the first when none is given. `--game <folder>` as
//! everywhere.

use std::path::Path;

use fauri_android::apk::{Options, Profile};
use fauri_android::bench::Bench;
use fauri_android::push::Push;
use fauri_editor_api::android::AndroidBuild;
use fauri_session::Game;

use crate::Args;

const USAGE: &str = "fauri android build | push | bench | list [<build>] (see docs/notes-ru.md)";

fn chosen<'a>(game: &'a Game, name: Option<&String>) -> Result<&'a AndroidBuild, String> {
    let builds = &game.project.android;
    let names = || builds.iter().map(|build| build.name.as_str()).collect::<Vec<_>>().join(", ");
    match name {
        Some(name) => builds.iter().find(|build| &build.name == name).ok_or_else(|| format!("{} has no Android build \"{name}\": {}", game.project.name, names())),
        None => builds.first().ok_or_else(|| format!("{}: project.ron names no `android` build", game.project.name)),
    }
}

/// The application's name per language from the game's texts (`app-name`), when it has one.
fn app_names(game: &Game) -> Result<Vec<(String, String)>, String> {
    let names = fauri_loc::app_names(&fauri_loc::Locales::find(&game.dir)?)?;
    Ok(names.map(|names| names.names.into_iter().map(|name| (name.lang.to_string(), name.name)).collect()).unwrap_or_default())
}

fn flags_property(build: &AndroidBuild) -> Result<String, String> {
    build.flags_property.clone().ok_or_else(|| format!("the Android build \"{}\" names no `flags_property`", build.name))
}

pub fn android(args: &Args) -> Result<bool, String> {
    let game = Game::above(Path::new(args.value("--game").unwrap_or(".")))?;
    let (what, name) = (args.plain.first().map(String::as_str), args.plain.get(1));
    if what == Some("list") {
        for build in &game.project.android {
            println!("{:<12} {:<16} {:<28} dist/{}", build.name, build.package, build.app_id, build.apk);
        }
        return Ok(true);
    }
    let build = chosen(&game, name)?;
    let device = args.value("--device").map(str::to_owned);
    match what {
        Some("build") => {
            let profile = if args.flag("--debug") { Profile::Debug } else if args.flag("--fast") { Profile::Fast } else { Profile::Release };
            let options = Options { profile, abi: args.value("--abi").map(str::to_owned), install: args.flag("--install"), app_names: app_names(&game)? };
            fauri_android::apk::build(&game.dir, &game.assets, build, &options)?;
        }
        Some("push") => {
            let since = args.value("--since").unwrap_or("HEAD").to_owned();
            let push = Push { app_id: build.app_id.clone(), flags_property: flags_property(build)?, assets: game.assets.clone(), since, all: args.flag("--all"), device, restart: args.flag("--restart"), clear: args.flag("--clear") };
            fauri_android::push::push(&push)?;
        }
        Some("bench") => {
            let flags = args.value("--flags").map(str::to_owned).unwrap_or_else(|| build.bench_flags.clone());
            let seconds = args.value("--seconds").map(|text| text.parse().map_err(|_| format!("--seconds {text}: not a number"))).transpose()?.unwrap_or(30);
            let bench = Bench { app_id: build.app_id.clone(), flags_property: flags_property(build)?, flags, seconds, device };
            let log = fauri_android::cargo::metadata(&game.dir.join(&build.workspace), &build.package)?.target_dir.join("android").join(format!("bench-{}.log", build.name));
            fauri_android::bench::bench(&bench, &log)?;
        }
        _ => return Err(USAGE.to_owned()),
    }
    Ok(true)
}
