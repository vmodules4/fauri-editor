//! The hub's session (`fauri_session`): started with the hub and served on the bus; a project is
//! taken in when it is opened. The running job shows in the status line, the problems in the
//! project's Problems section: what failed, for which file, and what the tool said.

use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use bevy::prelude::*;
use fauri_editor_ui::{Add, Card, Note, Progress, Tasks, Tone};
use fauri_session::game::same;
use fauri_session::proto::Envelope;
use fauri_session::{Job, JobState, Service, bus};

use crate::Hub;
use crate::page::Shown;

/// A problem's text is cut to this many lines; the whole is in `fauri status`.
const LINES: usize = 14;

#[derive(Resource)]
pub struct Session {
    pub service: Service,
    heard: Mutex<Receiver<Envelope>>,
}

impl Session {
    /// The problems of the project in `dir`.
    pub fn problems(&self, dir: &std::path::Path) -> Vec<fauri_session::Problem> {
        self.service.view().problems.into_iter().filter(|(project, _)| same(project, dir)).map(|(_, problem)| problem).collect()
    }

    /// What the session said since the last call.
    pub fn events(&self) -> Vec<Envelope> {
        self.heard.lock().map(|heard| heard.try_iter().collect()).unwrap_or_default()
    }
}

pub fn plugin(app: &mut App) {
    let service = Service::start();
    if let Err(error) = bus::serve(&service) {
        warn!("{error}: the editor, Blender and `fauri` talk to that one");
    }
    let heard = Mutex::new(service.subscribe());
    app.insert_resource(Session { service, heard }).add_systems(Update, show);
}

/// The task of a job's bar.
pub fn task(job: &Job) -> String {
    format!("job:{}", job.id)
}

/// The bar of the status line: of the job that runs, whichever page is open.
pub const NOW: &str = "now";

/// The jobs' steps go to their bars; what else changed in the session builds the page again.
fn show(session: Res<Session>, mut hub: ResMut<Hub>, mut tasks: ResMut<Tasks>, mut seen: Local<Option<(u64, Vec<u64>)>>) {
    let view = session.service.view();
    // The last one begun: a game that runs in its own window says nothing more.
    let running = view.jobs.iter().rev().find(|job| job.state == JobState::Running);
    for job in view.jobs.iter().filter(|job| !job.over()) {
        let line = match job.state {
            JobState::Queued => "Waiting for the jobs before it",
            _ if job.text.is_empty() => "Starting...",
            _ => &job.text,
        };
        tasks.set(&task(job), Progress::new(line, job.part));
    }
    tasks.keep(|key| !key.starts_with("job:") || view.jobs.iter().any(|job| !job.over() && task(job) == key));
    tasks.mirror(running.filter(|job| job.part.is_some()).map(task).as_deref(), NOW);
    // A job that begins or ends to say how far it is gets or loses its bar.
    let measured: Vec<u64> = view.jobs.iter().filter(|job| job.part.is_some()).map(|job| job.id).collect();
    let now = Some((view.version, measured));
    let name = |dir: &std::path::Path| hub.entries.iter().find(|entry| same(&entry.dir, dir)).and_then(|entry| entry.project.as_ref().ok()).map_or_else(|| dir.display().to_string(), |project| project.name.clone());
    if *seen == now {
        if let Some(job) = running.filter(|job| job.part.is_some()) {
            hub.status = format!("{}: {}: {}", name(&job.project), job.title, job.text);
        }
        return;
    }
    *seen = now;
    let waiting = view.jobs.iter().filter(|job| job.state == JobState::Queued).count();
    let status = match (running, view.jobs.iter().rev().find(|job| job.over())) {
        (Some(job), _) => Some(format!("{}: {}{}{}", name(&job.project), job.title, if job.text.is_empty() { "...".to_owned() } else { format!(": {}", job.text) }, if waiting > 0 { format!(" ({waiting} more waiting)") } else { String::new() })),
        (None, Some(job)) if job.state == JobState::Failed => Some(format!("{}: {} failed (see Problems)", name(&job.project), job.title)),
        (None, Some(job)) => Some(format!("{}: {}", name(&job.project), if job.text.is_empty() { &job.title } else { &job.text })),
        (None, None) => None,
    };
    if let Some(status) = status {
        hub.status = status;
    }
    hub.dirty = true;
}

/// The Problems section: a card a problem, the newest last.
pub fn problems(list: &mut ChildSpawnerCommands, shown: &Shown) {
    let problems = shown.session.problems(shown.dir);
    if problems.is_empty() {
        list.add(Note::new("No problems: every source is imported and every action ran.").tone(Tone::Good));
        return;
    }
    for problem in problems {
        list.add(Card::new(problem.title).line(cut(&problem.text)).edge(Tone::Bad));
    }
    list.add(Note::new("The whole text of each: `fauri status` in the project folder."));
}

fn cut(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let more = if lines.len() > LINES { format!("\n... {} more lines (fauri status)", lines.len() - LINES) } else { String::new() };
    format!("{}{more}", lines.iter().take(LINES).copied().collect::<Vec<_>>().join("\n"))
}
