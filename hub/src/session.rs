//! The hub's session (`fauri_session`): started with the hub and served on the bus; a project is
//! taken in when it is opened. The running job shows in the status line, the problems in the
//! project's Problems section: what failed, for which file, and what the tool said.

use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use bevy::prelude::*;
use fauri_session::proto::Envelope;
use fauri_session::{JobState, Service, bus};

use crate::Hub;
use crate::page::Shown;
use crate::ui::{BAD, CARD, DIM, GOOD, TEXT, label, note};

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
        self.service.view().problems.into_iter().filter(|(project, _)| fauri_session::game::same(project, dir)).map(|(_, problem)| problem).collect()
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

fn show(session: Res<Session>, mut hub: ResMut<Hub>, mut seen: Local<Option<u64>>) {
    let version = session.service.version();
    if *seen == Some(version) {
        return;
    }
    *seen = Some(version);
    // The page shows the sources' states and the problems.
    hub.dirty = true;
    let view = session.service.view();
    let name = |dir: &std::path::Path| hub.entries.iter().find(|entry| fauri_session::game::same(&entry.dir, dir)).and_then(|entry| entry.project.as_ref().ok()).map_or_else(|| dir.display().to_string(), |project| project.name.clone());
    let running = view.jobs.iter().find(|job| job.state == JobState::Running);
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
}

/// The Problems section: a card a problem, the newest last.
pub fn problems(list: &mut ChildSpawnerCommands, shown: &Shown) {
    let problems = shown.session.problems(shown.dir);
    if problems.is_empty() {
        list.spawn((Node { flex_shrink: 0.0, ..default() }, label("No problems: every source is imported and every action ran.", 14.0, GOOD)));
        return;
    }
    for problem in problems {
        let card = Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), flex_shrink: 0.0, border: UiRect::left(Val::Px(3.0)), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
        list.spawn((card, BackgroundColor(CARD), BorderColor::all(BAD))).with_children(|card| {
            card.spawn(label(problem.title, 15.0, TEXT));
            card.spawn(label(cut(&problem.text), 12.0, DIM));
        });
    }
    note(list, "The whole text of each: `fauri status` in the project folder.");
}

fn cut(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let more = if lines.len() > LINES { format!("\n... {} more lines (fauri status)", lines.len() - LINES) } else { String::new() };
    format!("{}{more}", lines.iter().take(LINES).copied().collect::<Vec<_>>().join("\n"))
}
