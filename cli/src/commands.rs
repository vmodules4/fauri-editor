//! The commands but `serve`. Each answers whether all went well (false: exit 1), or the error
//! that kept it from starting.

use std::path::{Path, PathBuf};

use fauri_session::bus::Client;
use fauri_session::check::Types;
use fauri_session::game::{clean, same};
use fauri_session::import::{Failure, From};
use fauri_session::lock::Lock;
use fauri_session::{Event, Job, JobState, Request, sources, tools};

use crate::Args;

pub fn import(args: &Args) -> Result<bool, String> {
    let game = args.game()?;
    let blend = args.plain.first().map(|file| clean(Path::new(file)));
    let (exported, force, push) = (args.flag("--exported"), args.flag("--force"), args.flag("--push"));
    let links = args.all("--link");
    if let Some(mut client) = Client::connect("fauri", &game.dir) {
        client.send(&Request::Import { blend, exported, links, force, push }).map_err(|error| error.to_string())?;
        return through(&mut client);
    }
    let all = sources::list(&game)?;
    let lock = Lock::load(&game);
    let chosen: Vec<_> = match &blend {
        Some(blend) => vec![all.iter().find(|source| same(&source.blend, blend)).ok_or_else(|| format!("nothing is made of {}: put it below art/scenes or art/prefabs, or name it in import.ron (section `blender`).", game.relative(blend)))?],
        None => all.iter().filter(|source| force || !lock.fresh(&game, source)).collect(),
    };
    let from = if exported { From::Exported { links: links.iter().map(|link| clean(link)).collect() } } else { From::Blend };
    let mut ok = true;
    for source in &chosen {
        match fauri_session::import::import(&game, source, &from) {
            Ok(text) => println!("{text}"),
            Err(Failure::Tool(_, text) | Failure::Source(text)) => {
                eprintln!("{}: {text}", game.relative(&source.blend));
                ok = false;
            }
        }
    }
    if chosen.is_empty() {
        println!("nothing to import: the assets are made of the sources as they are");
    }
    let after = game.project.after_import.as_ref().and_then(|name| game.project.actions.iter().find(|action| &action.name == name));
    if let (true, true, Some(action)) = (ok, push, after) {
        let done = fauri_session::run::run(&mut fauri_session::tools::action(&action.program, &action.args, &game.dir))?;
        println!("{}", done.tail(if done.ok { 1 } else { 10 }));
        ok = done.ok;
    }
    Ok(ok)
}

/// Waits for the jobs the session made of the request, printing each as it ends.
pub fn through(client: &mut Client) -> Result<bool, String> {
    let (mut waiting, mut over, mut ok): (Option<Vec<u64>>, Vec<Job>, bool) = (None, Vec::new(), true);
    loop {
        match client.event().ok_or("the session went away")? {
            Event::Refused { why } => return Err(why),
            Event::Accepted { ids } if ids.is_empty() => {
                println!("nothing to import: the assets are made of the sources as they are");
                return Ok(true);
            }
            Event::Accepted { ids } => waiting = Some(ids),
            Event::Job(job) if job.over() => over.push(job),
            _ => {}
        }
        let Some(ids) = &mut waiting else { continue };
        for job in over.drain(..).filter(|job| ids.contains(&job.id)).collect::<Vec<_>>() {
            ids.retain(|id| *id != job.id);
            if job.state == JobState::Failed {
                eprintln!("{} failed: {}", job.title, job.text);
                ok = false;
            } else {
                println!("{}", job.text);
            }
        }
        if ids.is_empty() {
            return Ok(ok);
        }
    }
}

pub fn check(args: &Args) -> Result<bool, String> {
    let game = args.game()?;
    let types = if args.flag("--no-types") { Types::Skip } else { Types::Editor(args.value("--editor").map(PathBuf::from)) };
    let (imported, problems) = fauri_session::check::check(&game, &types, &mut |line| println!("{line}"));
    if problems.is_empty() {
        println!("check OK: {imported} sources give the assets in git");
        return Ok(true);
    }
    eprintln!("check FAILED:");
    for problem in &problems {
        eprintln!("  {problem}");
    }
    Ok(false)
}

pub fn status(args: &Args) -> Result<bool, String> {
    let game = args.game()?;
    if let Some(problem) = game.engine_problem() {
        println!("problem [engine] {problem}");
    }
    if let Some(mut client) = Client::connect("fauri", &game.dir) {
        client.send(&Request::Status).map_err(|error| error.to_string())?;
        loop {
            let Event::Status { jobs, problems, clients } = client.event().ok_or("the session went away")? else { continue };
            for job in jobs.iter().filter(|job| !job.over()) {
                println!("{:?}: {}", job.state, job.title);
            }
            for problem in &problems {
                println!("problem [{}] {}: {}", problem.key, problem.title, problem.text);
            }
            for client in &clients {
                println!("client: {client}");
            }
            println!("session: {} job(s) waiting or running, {} problem(s)", jobs.iter().filter(|job| !job.over()).count(), problems.len());
            return Ok(problems.is_empty());
        }
    }
    let (all, lock) = (sources::list(&game)?, Lock::load(&game));
    let stale: Vec<_> = all.iter().filter(|source| !lock.fresh(&game, source)).collect();
    for source in &stale {
        println!("stale: {}", game.relative(&source.blend));
    }
    println!("no session runs on this project; {} of {} sources are stale", stale.len(), all.len());
    Ok(stale.is_empty())
}

pub fn sources(args: &Args) -> Result<bool, String> {
    let game = args.game()?;
    let all = sources::list(&game)?;
    if args.flag("--json") {
        println!("{}", serde_json::json!({ "game": game.dir, "assets": game.assets, "sources": all }));
    } else {
        for source in &all {
            println!("{}\t{}", game.relative(&source.blend), source.target);
        }
    }
    Ok(true)
}

pub fn report(args: &Args) -> Result<bool, String> {
    let blend = clean(Path::new(args.plain.first().ok_or("fauri report <file.blend> [<problem>]")?));
    let game = fauri_session::Game::above(&blend)?;
    let problem = args.plain.get(1).cloned().unwrap_or_default();
    if let Some(mut client) = Client::connect("fauri", &game.dir) {
        client.send(&Request::Report { blend, problem }).map_err(|error| error.to_string())?;
        // Answered, so the line is through before this ends.
        client.send(&Request::Status).map_err(|error| error.to_string())?;
        while !matches!(client.event(), Some(Event::Status { .. }) | None) {}
    }
    Ok(true)
}

pub fn set(args: &Args) -> Result<bool, String> {
    let [what, file] = args.plain.as_slice() else { return Err("fauri set blender <blender executable> | auto\nfauri set after-import on | off [--game <folder>]\nfauri set updates ask | auto | off".to_owned()) };
    if what == "after-import" {
        let game = fauri_session::Game::above(Path::new(args.value("--game").unwrap_or(".")))?;
        let mut settings = tools::Settings::load();
        settings.after_import.retain(|project| !same(project, &game.dir));
        if file == "on" {
            settings.after_import.push(game.dir.clone());
        }
        settings.save()?;
        println!("{}: after an import {}", game.project.name, match (&game.project.after_import, file == "on") {
            (Some(action), true) => format!("\"{action}\" runs"),
            (None, true) => "nothing runs (project.ron names no `after_import`)".to_owned(),
            (_, false) => "nothing runs".to_owned(),
        });
        return Ok(true);
    }
    if what == "updates" {
        let mode = match file.as_str() {
            "ask" => tools::Updates::Ask,
            "auto" => tools::Updates::Auto,
            "off" => tools::Updates::Off,
            _ => return Err("fauri set updates ask | auto | off".to_owned()),
        };
        let mut settings = tools::Settings::load();
        settings.updates = mode;
        settings.save()?;
        println!("a newer hub is {}", match mode {
            tools::Updates::Ask => "offered with a button",
            tools::Updates::Auto => "installed when it is found",
            tools::Updates::Off => "not looked for",
        });
        return Ok(true);
    }
    if what != "blender" {
        return Err(format!("fauri set: {what} is not a setting (blender, after-import, updates)"));
    }
    if file == "auto" {
        let mut settings = tools::Settings::load();
        settings.blender = None;
        settings.save()?;
        println!("Blender: {}", tools::blender().map_or_else(|error| error, |file| file.display().to_string()));
        return Ok(true);
    }
    // A Blender already on the machine: it must be new enough, and gets the add-ons only.
    let file = clean(Path::new(file));
    fauri_session::toolchain::choose(&file, &mut fauri_session::step::print())?;
    println!("Blender: {}", file.display());
    Ok(true)
}
