//! The session's two threads. The worker takes the queue's jobs one at a time and runs them
//! outside the lock; the watcher looks at each open project's sources twice a second and
//! queues the import of the stale ones.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use crate::game::Game;
use crate::import::{Failure, From, import};
use crate::proto::JobState;
use crate::run::run;
use crate::service::{Service, Task, Work};
use crate::watch::Seen;

/// The game's own script that sends its changed assets to the headset, run after an import
/// that asked for it.
const PUSH: &str = "push-quest.ps1";

pub(crate) fn start(service: &Service) {
    let (worker, watcher) = (service.clone(), service.clone());
    std::thread::spawn(move || work(&worker));
    std::thread::spawn(move || watch(&watcher));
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
        let result = run_task(&task);
        let mut state = service.state();
        let dir = task.game.dir.clone();
        match (&task.work, result) {
            (Work::Import { source, push, .. }, Ok(text)) => {
                state.problem(&dir, &format!("import:{}", source.source), "", None);
                for tool in ["blender", "converter", "scripts"] {
                    state.problem(&dir, &format!("tools:{tool}"), "", None);
                }
                state.update(task.id, JobState::Done, text);
                if *push && task.game.dir.join(PUSH).is_file() {
                    let args = ["-NoProfile", "-File", PUSH].map(str::to_owned).to_vec();
                    state.enqueue(&task.game, "Push to Quest".into(), Work::Command { key: "push".into(), program: "pwsh".into(), args });
                }
            }
            (Work::Import { source, .. }, Err(failure)) => {
                let (key, title, text) = match failure {
                    Failure::Tool(tool, text) => (format!("tools:{tool}"), "A program is missing".to_owned(), text),
                    Failure::Source(text) => (format!("import:{}", source.source), task.game.relative(&source.blend), text),
                };
                state.problem(&dir, &key, &title, Some(text.clone()));
                state.update(task.id, JobState::Failed, text);
            }
            (Work::Command { key, .. }, Ok(text)) => {
                state.problem(&dir, key, "", None);
                state.update(task.id, JobState::Done, text);
            }
            (Work::Command { key, .. }, Err(failure)) => {
                let text = match failure {
                    Failure::Tool(_, text) | Failure::Source(text) => text,
                };
                let title = state.jobs.iter().find(|job| job.id == task.id).map(|job| job.title.clone()).unwrap_or_default();
                state.problem(&dir, key, &title, Some(text.clone()));
                state.update(task.id, JobState::Failed, text);
            }
        }
    }
}

fn run_task(task: &Task) -> Result<String, Failure> {
    match &task.work {
        Work::Import { source, from, .. } => import(&task.game, source, from),
        Work::Command { program, args, .. } => {
            let done = run(Command::new(program).args(args).current_dir(&task.game.dir)).map_err(Failure::Source)?;
            if done.ok { Ok(done.tail(1)) } else { Err(Failure::Source(done.tail(10))) }
        }
    }
}

fn watch(service: &Service) {
    let mut seen: HashMap<PathBuf, Seen> = HashMap::new();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let projects: Vec<(Game, Vec<crate::sources::Source>)> = {
            let state = service.state();
            if state.stop {
                return;
            }
            state.projects.iter().map(|open| (open.game.clone(), open.sources.clone())).collect()
        };
        seen.retain(|dir, _| projects.iter().any(|(game, _)| game.dir == *dir));
        for (game, sources) in projects {
            let seen = seen.entry(game.dir.clone()).or_default();
            if seen.list_changed(&game) {
                service.reload(&game.dir);
                continue;
            }
            let stale = seen.stale(&game, &sources);
            if stale.is_empty() {
                continue;
            }
            let mut state = service.state();
            for source in stale {
                let queued = state.queue.iter().any(|task| matches!(&task.work, Work::Import { source: other, .. } if other.source == source.source));
                if !queued {
                    state.enqueue(&game, format!("Import {}", game.relative(&source.blend)), Work::Import { source, from: From::Blend, push: false });
                }
            }
            drop(state);
            service.wake();
        }
    }
}
