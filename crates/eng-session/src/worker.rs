//! The session's two threads. The worker takes the queue's jobs one at a time and runs them
//! outside the lock; the watcher looks at each open project's sources twice a second and
//! queues the import of the stale ones, and reads the list of sources again every few seconds
//! (a `.blend` put below `art/scenes` is a source without any list changing).

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::game::{Game, same};
use crate::import::{Failure, From, import};
use crate::proto::{Event, JobState};
use crate::run::run;
use crate::service::{Service, Task, Work};
use crate::watch::Seen;

/// The game's own script that sends its changed assets to the headset, run after an import
/// that asked for it.
const PUSH: &str = "push-quest.ps1";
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
}

/// A failed import as a problem: a missing program is one problem whatever the source.
fn problem(game: &Game, source: &crate::sources::Source, failure: Failure) -> (String, String, String) {
    match failure {
        Failure::Tool(tool, text) => (format!("tools:{tool}"), "A program is missing".to_owned(), text),
        Failure::Source(text) => (format!("import:{}", source.source), game.relative(&source.blend), text),
    }
}

fn run_task(service: &Service, task: &Task) -> End {
    let game = &task.game;
    let mut say = |text: String| service.state().update(task.id, JobState::Running, text);
    match &task.work {
        Work::Import { source, from, push } => {
            let wants_push = *push && game.dir.join(PUSH).is_file();
            let push = || ("Push to Quest".to_owned(), Work::Command { key: "push".into(), program: "pwsh".into(), args: ["-NoProfile", "-File", PUSH].map(str::to_owned).to_vec() });
            End {
                result: import(game, source, from).map_err(|failure| problem(game, source, failure)),
                solved: std::iter::once(format!("import:{}", source.source)).chain(TOOLS.map(str::to_owned)).collect(),
                then: wants_push.then(push).into_iter().collect(),
            }
        }
        Work::Command { key, program, args } => {
            let title = service.state().jobs.iter().find(|job| job.id == task.id).map(|job| job.title.clone()).unwrap_or_default();
            let done = run(Command::new(program).args(args).current_dir(&game.dir));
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
        Work::New { kind, name } => {
            let key = format!("new:{name}");
            let fail = |text: String| (key.clone(), format!("New {} {name}", kind.word()), text);
            let made = crate::create::create(game, *kind, name).map_err(fail).and_then(|blend| {
                service.reload(&game.dir);
                let source = service.sources(&game.dir).into_iter().find(|source| same(&source.blend, &blend)).ok_or_else(|| fail(format!("{} was made, but the import list does not take it as a source", game.relative(&blend))))?;
                let text = import(game, &source, &From::Blend).map_err(|failure| problem(game, &source, failure))?;
                service.state().emit(&game.dir, 0, Event::Said { from: "session".into(), topic: "created".into(), data: json!({ "blend": source.blend, "target": source.target }) });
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
