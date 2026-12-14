//! What goes over the bus, a JSON value a line: a client's [`Request`]s and the session's
//! [`Event`]s. The first request is `hello`; after `welcome` the client hears the project's
//! events (but what it said itself).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    /// What it is about (`import:art/export/manual.glb`, `tools:blender`): solved, or found
    /// again, by that key.
    pub key: String,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: u64,
    pub project: PathBuf,
    pub title: String,
    pub state: JobState,
    /// What it made, or why it failed.
    pub text: String,
}

impl Job {
    pub fn over(&self) -> bool {
        matches!(self.state, JobState::Done | JobState::Failed)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    /// Who is there (`blender`, `editor`, `eng`...) and for which project folder.
    Hello { role: String, project: PathBuf },
    /// Import `blend`, or with none every stale source (`force`: every source). `exported`:
    /// the sender has written the export itself (Blender's add-on, with the files it links).
    Import {
        #[serde(default)]
        blend: Option<PathBuf>,
        #[serde(default)]
        exported: bool,
        #[serde(default)]
        links: Vec<PathBuf>,
        #[serde(default)]
        force: bool,
        #[serde(default)]
        push: bool,
    },
    /// A new scene or prefab of that name, from the template.
    New { kind: crate::create::Kind, name: String },
    /// The hub's own Blender, installed and prepared.
    Install,
    /// That Blender, already on the machine, made the one in use (only the add-ons go in).
    Choose { blender: PathBuf },
    /// The project's action of that name (`project.ron`), with further arguments.
    Run {
        action: String,
        #[serde(default)]
        args: Vec<String>,
    },
    /// A problem the sender found with `blend` itself (its export failed).
    Report { blend: PathBuf, problem: String },
    Status,
    /// Show these objects of `file` (an asset path) in Blender, starting one if none has it.
    Edit { file: String, ids: Vec<String> },
    /// To the project's other clients, as it is: `open` (`file`), `select` (`file`, `ids`),
    /// `camera` (`file`, `position`, `rotation`), `shows` (`file`, `fresh`, `fov`: what the
    /// editor has open and its camera's angle), `dock` (`file`, `hwnd`, `rect`, `holes`,
    /// `hidden`: Blender's place for the editor's window inside its own), `layout` (`file`,
    /// `to`: Blender's next layout of the view); `file` (`target`) tells the session what the
    /// sender has open.
    Say { topic: String, data: Value },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Welcome,
    /// The session does not serve that project (or the request cannot be done).
    Refused { why: String },
    /// The jobs an `import` request became.
    Accepted { ids: Vec<u64> },
    Job(Job),
    /// The project's problems, all of them, whenever they change.
    Problems(Vec<Problem>),
    Status {
        jobs: Vec<Job>,
        problems: Vec<Problem>,
        /// The project's clients: role and what it has open.
        #[serde(default)]
        clients: Vec<String>,
    },
    Said { from: String, topic: String, data: Value },
}

/// An event with the project it is about and the connection it comes from (0: the session).
#[derive(Debug, Clone)]
pub struct Envelope {
    pub project: PathBuf,
    pub origin: u64,
    pub event: Event,
}
