//! What the session holds behind its lock: the open projects, the queue, the recent jobs, the
//! problems, the bus's clients and who listens.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex};

use crate::create::Kind;
use crate::game::{Game, same};
use crate::import::From;
use crate::proto::{Envelope, Event, Job, JobState, Problem};
use crate::sources::Source;
use crate::step::Step;

/// How many finished jobs are remembered.
const KEPT: usize = 40;

#[derive(Debug, Clone)]
pub(crate) enum Work {
    Import { source: Source, from: From, push: bool },
    /// A program run in the project folder; its failure is the problem `key`.
    Command { key: String, program: String, args: Vec<String> },
    /// The hub's own Blender, installed and prepared.
    Install,
    /// The hub's own compiler, downloaded.
    Compiler,
    /// The project's desktop build; `run`: started when it is built, with these arguments.
    Desktop { run: Option<Vec<String>> },
    /// A Blender already on the machine made the one in use: only the add-ons go into it.
    Choose(PathBuf),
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

/// A client of the bus.
pub(crate) struct Client {
    pub id: u64,
    pub project: PathBuf,
    pub role: String,
    /// What it has open, as an asset path (`scenes/room.bsn`); a Blender says so.
    pub file: Option<String>,
}

#[derive(Default)]
pub(crate) struct State {
    pub projects: Vec<Open>,
    pub queue: VecDeque<Task>,
    pub jobs: Vec<Job>,
    pub problems: Vec<(PathBuf, Problem)>,
    pub listeners: Vec<Sender<Envelope>>,
    pub clients: Vec<Client>,
    /// What to select in a file once a Blender has it open: asset path -> the objects' ids.
    pub pending: HashMap<String, Vec<String>>,
    next: u64,
    pub version: u64,
    pub stop: bool,
}

#[derive(Default)]
pub(crate) struct Inner {
    pub state: Mutex<State>,
    pub wake: Condvar,
}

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
        let job = Job { id: self.next, project: game.dir.clone(), title, state: JobState::Queued, text: String::new(), part: None };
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

    /// A job that runs on a thread of its own, beside the queue: listed as running at once.
    pub fn begin(&mut self, game: &Game, title: String) -> u64 {
        self.next += 1;
        let job = Job { id: self.next, project: game.dir.clone(), title, state: JobState::Running, text: String::new(), part: None };
        self.jobs.push(job.clone());
        self.emit(&game.dir, 0, Event::Job(job));
        self.next
    }

    /// The job's new state, told to the listeners.
    pub fn update(&mut self, id: u64, state: JobState, text: String) {
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else { return };
        (job.state, job.text, job.part) = (state, text, None);
        let job = job.clone();
        self.emit(&job.project.clone(), 0, Event::Job(job));
    }

    /// How far the running job is. Nothing a window is built of changes: [`State::version`]
    /// stays, the listeners hear it.
    pub fn step(&mut self, id: u64, step: Step) {
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else { return };
        (job.text, job.part) = (step.text, step.part);
        let (version, job) = (self.version, job.clone());
        self.emit(&job.project.clone(), 0, Event::Job(job));
        self.version = version;
    }
}

