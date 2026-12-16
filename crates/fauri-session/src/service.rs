//! The session: the open projects, the queue of jobs (run one at a time by `worker`), the
//! recent jobs and the problems (`state`). Everything that wants something done asks here - the
//! hub's buttons, the bus's clients, the watcher of the sources - and everything that shows
//! what goes on reads [`View`] or listens ([`Service::subscribe`]).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, MutexGuard};


use crate::create::Kind;
use crate::game::{Game, same};
use crate::import::From;
use crate::proto::{Envelope, Event, Job, Problem};
use crate::sources::{self, Source};
use crate::topic::Topic;
pub(crate) use crate::state::{Inner, Open, State, Task, Work};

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

    /// Runs the project's action of that name (`project.ron`, read again now) with the
    /// further arguments: queued as a job, or - a detached one, a window of its own - started at
    /// once beside the queue. Its failure is the problem `action:<name>`.
    pub fn run(&self, dir: &Path, name: &str, more: &[String]) -> Result<u64, String> {
        let game = Game::open(dir)?;
        let action = game.project.actions.iter().find(|action| action.name == name).ok_or_else(|| format!("{} has no action \"{name}\" (project.ron, `actions`)", game.project.name))?;
        let work = Work::Command { key: format!("action:{name}"), program: action.program.clone(), args: action.args.iter().chain(more).cloned().collect() };
        if !action.detached {
            return self.queue(dir, name.to_owned(), work);
        }
        if !self.knows(dir) {
            return Err("the session does not have that project open".to_owned());
        }
        let id = self.state().begin(&game, name.to_owned());
        let service = self.clone();
        std::thread::spawn(move || crate::worker::alone(&service, Task { id, game, work }));
        Ok(id)
    }

    /// Whether the project's `after_import` action runs after each import (kept in the hub's
    /// settings).
    pub fn after_import(&self, dir: &Path) -> bool {
        crate::tools::Settings::load().after_import.iter().any(|project| same(project, dir))
    }

    pub fn set_after_import(&self, dir: &Path, on: bool) -> Result<(), String> {
        let mut settings = crate::tools::Settings::load();
        settings.after_import.retain(|project| !same(project, dir));
        if on {
            settings.after_import.push(crate::game::clean(dir));
        }
        settings.save()?;
        self.state().version += 1;
        Ok(())
    }

    /// Queues the install of the hub's own Blender (a job of the project that asked).
    pub fn install(&self, dir: &Path) -> Result<u64, String> {
        self.queue(dir, format!("Install Blender {}", crate::toolchain::BLENDER_VERSION), Work::Install)
    }

    /// Queues the install of the hub's own compiler (a job of the project that asked).
    pub fn install_compiler(&self, dir: &Path) -> Result<u64, String> {
        self.queue(dir, format!("Install the compiler (Rust {})", crate::compiler::RUST_VERSION), Work::Compiler)
    }

    /// Queues the project's desktop build; `run`: the game is started when it is built, with
    /// these arguments.
    pub fn desktop(&self, dir: &Path, run: Option<Vec<String>>) -> Result<u64, String> {
        let game = self.game(dir).ok_or("the session does not have that project open")?;
        crate::desktop::folder(&game)?;
        self.queue(dir, if run.is_some() { "Build and run".to_owned() } else { "Build for this computer".to_owned() }, Work::Desktop { run })
    }

    /// Queues making a Blender already on the machine the one in use (refused at once when it
    /// is too old or no Blender).
    pub fn choose(&self, dir: &Path, blender: &Path) -> Result<u64, String> {
        if let Some(why) = crate::blenders::refusal(blender) {
            return Err(why);
        }
        self.queue(dir, format!("Set up {}", blender.display()), Work::Choose(blender.to_path_buf()))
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
        self.state().clients.iter().any(|client| client.role == role && same(&client.project, dir))
    }

    /// The project's clients, as lines: role and what it has open.
    pub fn clients(&self, dir: &Path) -> Vec<String> {
        self.state().clients.iter().filter(|client| same(&client.project, dir)).map(|client| format!("{} {}", client.role, client.file.as_deref().unwrap_or("")).trim().to_owned()).collect()
    }

    /// A client says what it has open (an asset path); what waited to be selected there is
    /// said to it.
    pub fn opened(&self, dir: &Path, client: u64, file: &str) {
        let mut state = self.state();
        if let Some(found) = state.clients.iter_mut().find(|found| found.id == client) {
            found.file = Some(file.to_owned());
        }
        if let Some(ids) = state.pending.remove(file) {
            state.emit(dir, 0, Event::Said { from: "session".into(), said: Topic::Select { file: file.to_owned(), ids } });
        }
    }

    /// Shows the objects `ids` of `file` (an asset path made in Blender) in Blender: the
    /// Blender that has the file open selects them; with none, one is started on its `.blend`
    /// and selects them when it has it open.
    pub fn edit(&self, dir: &Path, file: &str, ids: Vec<String>) -> Result<(), String> {
        let source = self.sources(dir).into_iter().find(|source| source.target == file).ok_or_else(|| format!("{file} is not made in Blender"))?;
        let mut state = self.state();
        let open = state.clients.iter().any(|client| client.role == "blender" && same(&client.project, dir) && client.file.as_deref() == Some(file));
        if open {
            state.emit(dir, 0, Event::Said { from: "session".into(), said: Topic::Select { file: file.to_owned(), ids } });
            return Ok(());
        }
        state.pending.insert(file.to_owned(), ids);
        drop(state);
        crate::launch::blender(&source.blend, None)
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
    pub fn say(&self, dir: &Path, origin: u64, from: &str, said: Topic) {
        self.state().emit(dir, origin, Event::Said { from: from.to_owned(), said });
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
