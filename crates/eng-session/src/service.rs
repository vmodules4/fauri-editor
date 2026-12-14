//! The session: the open projects, the queue of jobs (run one at a time by `worker`), the
//! recent jobs and the problems. Everything that wants something done asks here - the hub's
//! buttons, the bus's clients, the watcher of the sources - and everything that shows what
//! goes on reads [`View`] or listens ([`Service::subscribe`]).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use serde_json::Value;

use crate::game::{Game, same};
use crate::create::Kind;
use crate::import::From;
use crate::proto::{Envelope, Event, Job, JobState, Problem};
use crate::sources::{self, Source};

/// How many finished jobs are remembered.
const KEPT: usize = 40;

#[derive(Debug, Clone)]
pub(crate) enum Work {
    Import { source: Source, from: From, push: bool },
    /// A program run in the project folder; its failure is the problem `key`.
    Command { key: String, program: String, args: Vec<String> },
    /// The hub's own Blender, installed and prepared.
    Install,
    /// A new scene or prefab from the template, imported at once.
    New { kind: Kind, name: String },
}

pub(crate) struct Task {
    pub id: u64,
    pub game: Game,
    pub work: Work,
}

pub(crate) struct Open {
    pub game: Game,
    pub sources: Vec<Source>,
}

#[derive(Default)]
pub(crate) struct State {
    pub projects: Vec<Open>,
    pub queue: VecDeque<Task>,
    pub jobs: Vec<Job>,
    pub problems: Vec<(PathBuf, Problem)>,
    listeners: Vec<Sender<Envelope>>,
    /// The bus's clients: connection, project, role.
    pub clients: Vec<(u64, PathBuf, String)>,
    next: u64,
    version: u64,
    pub stop: bool,
}

#[derive(Default)]
pub(crate) struct Inner {
    pub state: Mutex<State>,
    pub wake: Condvar,
}

/// What a window shows: the jobs (oldest first) and the problems, with a number that changes
/// when they do.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    pub version: u64,
    pub jobs: Vec<Job>,
    pub problems: Vec<(PathBuf, Problem)>,
}

#[derive(Clone)]
pub struct Service(pub(crate) Arc<Inner>);

impl State {
    pub fn emit(&mut self, project: &Path, origin: u64, event: Event) {
        self.version += 1;
        let envelope = Envelope { project: project.to_path_buf(), origin, event };
        self.listeners.retain(|listener| listener.send(envelope.clone()).is_ok());
    }

    pub fn problems_of(&self, project: &Path) -> Vec<Problem> {
        self.problems.iter().filter(|(of, _)| same(of, project)).map(|(_, problem)| problem.clone()).collect()
    }

    /// Sets the problem `key` (or with no text, solves it) and tells the listeners.
    pub fn problem(&mut self, project: &Path, key: &str, title: &str, text: Option<String>) {
        let before = self.problems.len();
        self.problems.retain(|(of, problem)| !(same(of, project) && problem.key == key));
        if text.is_none() && self.problems.len() == before {
            return;
        }
        if let Some(text) = text {
            self.problems.push((project.to_path_buf(), Problem { key: key.to_owned(), title: title.to_owned(), text }));
        }
        let all = self.problems_of(project);
        self.emit(project, 0, Event::Problems(all));
    }

    pub fn enqueue(&mut self, game: &Game, title: String, work: Work) -> u64 {
        self.next += 1;
        let job = Job { id: self.next, project: game.dir.clone(), title, state: JobState::Queued, text: String::new() };
        self.jobs.push(job.clone());
        let over = self.jobs.iter().filter(|job| job.over()).count();
        if over > KEPT {
            // The oldest finished ones go.
            let mut extra = over - KEPT;
            self.jobs.retain(|job| {
                let goes = job.over() && extra > 0;
                extra -= usize::from(goes);
                !goes
            });
        }
        self.queue.push_back(Task { id: job.id, game: game.clone(), work });
        self.emit(&game.dir, 0, Event::Job(job));
        self.next
    }

    /// The job's new state, told to the listeners.
    pub fn update(&mut self, id: u64, state: JobState, text: String) {
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else { return };
        (job.state, job.text) = (state, text);
        let job = job.clone();
        self.emit(&job.project.clone(), 0, Event::Job(job));
    }
}

impl Service {
    /// Starts the session's two threads: the worker and the watcher of the sources.
    pub fn start() -> Self {
        let service = Self(Arc::default());
        crate::worker::start(&service);
        service
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Takes the project in: its sources are watched from now on. Its problems with the import
    /// list show as problems; only a folder that is no project is an error.
    pub fn open(&self, dir: &Path) -> Result<(), String> {
        let game = Game::open(dir)?;
        if self.knows(&game.dir) {
            return Ok(());
        }
        let sources = sources::list(&game);
        let mut state = self.state();
        state.problem(&game.dir, "sources", "The import list", sources.as_ref().err().cloned());
        state.projects.push(Open { game, sources: sources.unwrap_or_default() });
        Ok(())
    }

    pub fn close(&self, dir: &Path) {
        let mut state = self.state();
        state.projects.retain(|open| !same(&open.game.dir, dir));
        state.queue.retain(|task| !same(&task.game.dir, dir));
    }

    pub fn knows(&self, dir: &Path) -> bool {
        self.state().projects.iter().any(|open| same(&open.game.dir, dir))
    }

    /// Reads the project's import list again.
    pub fn reload(&self, dir: &Path) {
        let Some(game) = self.state().projects.iter().find(|open| same(&open.game.dir, dir)).map(|open| open.game.clone()) else { return };
        let sources = sources::list(&game);
        let mut state = self.state();
        state.problem(&game.dir, "sources", "The import list", sources.as_ref().err().cloned());
        if let (Ok(sources), Some(open)) = (sources, state.projects.iter_mut().find(|open| same(&open.game.dir, dir)))
            && open.sources != sources
        {
            open.sources = sources;
            // Who shows the sources reads them again.
            state.version += 1;
        }
    }

    /// Queues the import of `blend`, or with none of every stale source (`force`: of every
    /// source); the jobs' ids.
    pub fn import(&self, dir: &Path, blend: Option<&Path>, from: From, force: bool, push: bool) -> Result<Vec<u64>, String> {
        self.reload(dir);
        let mut state = self.state();
        let open = state.projects.iter().find(|open| same(&open.game.dir, dir)).ok_or("the session does not have that project open")?;
        let game = open.game.clone();
        let chosen: Vec<Source> = match blend {
            Some(blend) => vec![open.sources.iter().find(|source| same(&source.blend, blend)).cloned().ok_or_else(|| format!("nothing is made of {}: put it below art/scenes or art/prefabs, or name it in import.ron (section `blender`).", game.relative(blend)))?],
            None => {
                let lock = crate::lock::Lock::load(&game);
                open.sources.iter().filter(|source| force || !lock.fresh(&game, source)).cloned().collect()
            }
        };
        let ids = chosen.into_iter().map(|source| state.enqueue(&game, format!("Import {}", game.relative(&source.blend)), Work::Import { source, from: from.clone(), push })).collect();
        drop(state);
        self.wake();
        Ok(ids)
    }

    /// Queues a program run in the project folder.
    pub fn command(&self, dir: &Path, title: &str, key: &str, program: &str, args: &[String]) -> Result<u64, String> {
        self.queue(dir, title.to_owned(), Work::Command { key: key.to_owned(), program: program.to_owned(), args: args.to_vec() })
    }

    /// Queues the install of the hub's own Blender (a job of the project that asked).
    pub fn install(&self, dir: &Path) -> Result<u64, String> {
        self.queue(dir, format!("Install Blender {}", crate::toolchain::BLENDER_VERSION), Work::Install)
    }

    /// Queues a new scene or prefab; when it is made and imported the session says `created`
    /// (`blend`, `target`) to the project's clients and listeners.
    pub fn create(&self, dir: &Path, kind: Kind, name: &str) -> Result<u64, String> {
        let game = self.game(dir).ok_or("the session does not have that project open")?;
        crate::create::place(&game, kind, name)?;
        self.queue(dir, format!("New {} {name}", kind.word()), Work::New { kind, name: name.to_owned() })
    }

    fn queue(&self, dir: &Path, title: String, work: Work) -> Result<u64, String> {
        let game = self.game(dir).ok_or("the session does not have that project open")?;
        let id = self.state().enqueue(&game, title, work);
        self.wake();
        Ok(id)
    }

    pub fn game(&self, dir: &Path) -> Option<Game> {
        self.state().projects.iter().find(|open| same(&open.game.dir, dir)).map(|open| open.game.clone())
    }

    /// The project's sources as the session last read them.
    pub fn sources(&self, dir: &Path) -> Vec<Source> {
        self.state().projects.iter().find(|open| same(&open.game.dir, dir)).map(|open| open.sources.clone()).unwrap_or_default()
    }

    /// A client of that role (`editor`, `blender`) is connected for the project.
    pub fn has_client(&self, dir: &Path, role: &str) -> bool {
        self.state().clients.iter().any(|(_, of, has)| has == role && same(of, dir))
    }

    /// A problem something else found (`text` none: it is solved).
    pub fn report(&self, dir: &Path, key: &str, title: &str, text: Option<String>) {
        self.state().problem(dir, key, title, text);
    }

    /// A problem with a source's file itself, found by who has it open (Blender's export
    /// failed); the source's next good import solves it.
    pub fn report_source(&self, dir: &Path, blend: &Path, text: Option<String>) {
        let mut state = self.state();
        let Some(open) = state.projects.iter().find(|open| same(&open.game.dir, dir)) else { return };
        let title = open.game.relative(blend);
        let key = open.sources.iter().find(|source| same(&source.blend, blend)).map_or_else(|| title.clone(), |source| source.source.clone());
        state.problem(dir, &format!("import:{key}"), &title, text);
    }

    /// From one of the project's clients (`origin`) to the others.
    pub fn say(&self, dir: &Path, origin: u64, from: &str, topic: &str, data: Value) {
        self.state().emit(dir, origin, Event::Said { from: from.to_owned(), topic: topic.to_owned(), data });
    }

    pub fn subscribe(&self) -> Receiver<Envelope> {
        let (send, events) = channel();
        self.listen(send);
        events
    }

    /// Every event from now on goes to `listener` too, until its other end is dropped.
    pub fn listen(&self, listener: Sender<Envelope>) {
        self.state().listeners.push(listener);
    }

    pub fn view(&self) -> View {
        let state = self.state();
        View { version: state.version, jobs: state.jobs.clone(), problems: state.problems.clone() }
    }

    /// The number [`View::version`] has now.
    pub fn version(&self) -> u64 {
        self.state().version
    }

    pub fn stop(&self) {
        self.state().stop = true;
        self.0.wake.notify_all();
    }

    pub(crate) fn wake(&self) {
        self.0.wake.notify_all();
    }
}
