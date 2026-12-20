//! The session's two threads. The worker takes the queue's jobs one at a time and runs them
//! outside the lock; the watcher looks at each open project's sources twice a second and
//! queues the import of the stale ones, and reads the list of sources again every few seconds
//! (a `.blend` put below `art/scenes` is a source without any list changing). It checks the
//! game's translated texts when a file below `locales/` changes.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};


use crate::game::{Game, same};
use crate::import::{Failure, From, import};
use crate::proto::{Event, JobState};
use crate::follow;
use crate::step::Step;
use crate::service::{Service, Task, Work};
use crate::watch::Seen;

/// How often the sources are listed again.
const RELIST: Duration = Duration::from_secs(4);
const TOOLS: [&str; 3] = ["tools:blender", "tools:converter", "tools:scripts"];

pub(crate) fn start(service: &Service) {
    let (worker, watcher) = (service.clone(), service.clone());
    std::thread::spawn(move || work(&worker));
    std::thread::spawn(move || watch(&watcher));
}

/// How a job ended: its text, or the problem it leaves (key, title, text); the problems it
/// solved; what to queue after it.
struct End {
    result: Result<String, (String, String, String)>,
    solved: Vec<String>,
    then: Vec<(String, Work)>,
}

/// Runs a job that is not in the queue (a detached action) to its end.
pub(crate) fn alone(service: &Service, task: Task) {
    let end = run_task(service, &task);
    finish(service, &task, end);
}

fn finish(service: &Service, task: &Task, end: End) {
    let mut state = service.state();
    let dir = &task.game.dir;
    match end.result {
        Ok(text) => {
            for key in &end.solved {
                state.problem(dir, key, "", None);
            }
            state.update(task.id, JobState::Done, text);
            for (title, work) in end.then {
                state.enqueue(&task.game, title, work);
            }
        }
        Err((key, title, text)) => {
            state.problem(dir, &key, &title, Some(text.clone()));
            state.update(task.id, JobState::Failed, text);
        }
    }
}

fn work(service: &Service) {
    loop {
        let task = {
            let mut state = service.state();
            loop {
                if state.stop {
                    return;
                }
                if let Some(task) = state.queue.pop_front() {
                    state.update(task.id, JobState::Running, String::new());
                    break task;
                }
                state = service.0.wake.wait(state).unwrap_or_else(|poisoned| poisoned.into_inner());
            }
        };
        let end = run_task(service, &task);
        finish(service, &task, end);
    }
}

/// A failed import as a problem: a missing program is one problem whatever the source.
fn problem(game: &Game, source: &crate::sources::Source, failure: Failure) -> (String, String, String) {
    match failure {
        Failure::Tool(tool, text) => (format!("tools:{tool}"), if tool == "blender" { "Blender is not ready" } else { "A program is missing" }.to_owned(), text),
        Failure::Source(text) => (format!("import:{}", source.source), game.relative(&source.blend), text),
    }
}

fn run_task(service: &Service, task: &Task) -> End {
    let game = &task.game;
    let mut say = |step: Step| service.state().step(task.id, step);
    match &task.work {
        Work::Import { source, from, push } => {
            // What the project does after an import (send the assets to a headset), when the
            // request or the hub's switch asks for it.
            let after = (*push || service.after_import(&game.dir)).then_some(game.project.after_import.as_ref()).flatten().and_then(|name| game.project.actions.iter().find(|action| &action.name == name));
            let queued = |name: &str| service.state().queue.iter().any(|task| matches!(&task.work, Work::Command { key, .. } if key == &format!("action:{name}")));
            let then = after.filter(|action| !queued(&action.name)).map(|action| (action.name.clone(), Work::Command { key: format!("action:{}", action.name), program: action.program.clone(), args: action.args.clone() }));
            End {
                result: import(game, source, from).map_err(|failure| problem(game, source, failure)),
                solved: std::iter::once(format!("import:{}", source.source)).chain(TOOLS.map(str::to_owned)).collect(),
                then: then.into_iter().collect(),
            }
        }
        Work::Command { key, program, args } => {
            let title = service.state().jobs.iter().find(|job| job.id == task.id).map(|job| job.title.clone()).unwrap_or_default();
            // Without a compiler `cargo` would only fail to start: say what to do instead.
            let done = if program == "cargo" && crate::compiler::find().is_none() { Err(crate::compiler::MISSING.to_owned()) } else { follow::any(program, &mut crate::tools::action(program, args, &game.dir), &mut say) };
            let result = match done {
                Ok(done) if done.ok => Ok(done.tail(1)),
                Ok(done) => Err((key.clone(), title, done.tail(10))),
                Err(error) => Err((key.clone(), title, error)),
            };
            End { result, solved: vec![key.clone()], then: Vec::new() }
        }
        Work::Install => {
            let result = crate::toolchain::install(&mut say).map(|blender| format!("Blender is ready: {}", blender.display()));
            End { result: result.map_err(|text| ("tools:install".to_owned(), "Installing Blender".to_owned(), text)), solved: vec!["tools:install".into(), "tools:blender".into()], then: Vec::new() }
        }
        Work::Compiler => {
            let result = crate::compiler::install(&mut say).map(|()| crate::compiler::line());
            End { result: result.map_err(|text| ("tools:compiler".to_owned(), "Installing the compiler".to_owned(), text)), solved: vec!["tools:compiler".into()], then: Vec::new() }
        }
        Work::Desktop { run } => {
            let built = crate::desktop::build(game, &mut say).and_then(|exe| match run {
                Some(args) => crate::desktop::start(game, args).map(|exe| format!("started {}", exe.display())),
                None => Ok(format!("built {}", exe.display())),
            });
            End { result: built.map_err(|text| ("desktop".to_owned(), "Build for this computer".to_owned(), text)), solved: vec!["desktop".into()], then: Vec::new() }
        }
        Work::Choose(blender) => {
            let result = crate::toolchain::choose(blender, &mut say).map(|()| format!("Blender is ready: {}", blender.display()));
            End { result: result.map_err(|text| ("tools:install".to_owned(), "Setting up Blender".to_owned(), text)), solved: vec!["tools:install".into(), "tools:blender".into()], then: Vec::new() }
        }
        Work::New { kind, name } => {
            let key = format!("new:{name}");
            let fail = |text: String| (key.clone(), format!("New {} {name}", kind.word()), text);
            let made = crate::create::create(game, *kind, name).map_err(fail).and_then(|blend| {
                service.reload(&game.dir);
                let source = service.sources(&game.dir).into_iter().find(|source| same(&source.blend, &blend)).ok_or_else(|| fail(format!("{} was made, but the import list does not take it as a source", game.relative(&blend))))?;
                let text = import(game, &source, &From::Blend).map_err(|failure| problem(game, &source, failure))?;
                service.state().emit(&game.dir, 0, Event::Said { from: "session".into(), said: crate::topic::Topic::Created { blend: source.blend.clone(), target: source.target.clone() } });
                Ok(text)
            });
            End { result: made, solved: vec![key.clone()], then: Vec::new() }
        }
    }
}

fn watch(service: &Service) {
    let mut seen: HashMap<PathBuf, Seen> = HashMap::new();
    let mut listed = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let projects: Vec<(Game, Vec<crate::sources::Source>)> = {
            let state = service.state();
            if state.stop {
                return;
            }
            state.projects.iter().map(|open| (open.game.clone(), open.sources.clone())).collect()
        };
        let relist = listed.elapsed() > RELIST;
        if relist {
            listed = Instant::now();
        }
        seen.retain(|dir, _| projects.iter().any(|(game, _)| game.dir == *dir));
        for (game, sources) in projects {
            let seen = seen.entry(game.dir.clone()).or_default();
            if seen.texts_changed(&game) {
                service.texts(&game.dir, crate::texts::problems(&game));
            }
            if seen.list_changed(&game) || relist {
                service.reload(&game.dir);
                continue;
            }
            let stale = seen.stale(&game, &sources);
            if stale.is_empty() {
                continue;
            }
            let mut state = service.state();
            for source in stale {
                // A source that is being made (its job imports it) or already waits is left alone.
                let busy = state.queue.iter().any(|task| matches!(&task.work, Work::Import { source: other, .. } if other.source == source.source)) || state.jobs.iter().any(|job| !job.over() && job.title.starts_with("New ") && same(&job.project, &game.dir));
                if !busy {
                    state.enqueue(&game, format!("Import {}", game.relative(&source.blend)), Work::Import { source, from: From::Blend, push: false });
                }
            }
            drop(state);
            service.wake();
        }
    }
}
