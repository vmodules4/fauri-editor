//! The hub's session (`eng_session`): started with the hub and served on the bus; a project is
//! taken in when it is opened. The running job shows in the status line, the problems as a
//! list under the page: what failed, for which file, and what the tool said.

use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use bevy::prelude::*;
use eng_session::proto::Envelope;
use eng_session::{JobState, Service, bus};

use crate::Hub;
use crate::list::{CARD, DIM, TEXT, label};

const PROBLEM: Color = Color::srgb(0.95, 0.55, 0.45);
/// A problem's text is cut to this many lines; the whole is in `eng status`.
const LINES: usize = 6;

#[derive(Resource)]
pub struct Session {
    pub service: Service,
    heard: Mutex<Receiver<Envelope>>,
}

impl Session {
    /// What the session said since the last call.
    pub fn events(&self) -> Vec<Envelope> {
        self.heard.lock().map(|heard| heard.try_iter().collect()).unwrap_or_default()
    }
}

/// The node the problems are listed in.
#[derive(Component)]
pub struct Problems;

pub fn plugin(app: &mut App) {
    let service = Service::start();
    if let Err(error) = bus::serve(&service) {
        warn!("{error}: the editor, Blender and `eng` talk to that one");
    }
    let heard = Mutex::new(service.subscribe());
    app.insert_resource(Session { service, heard }).add_systems(Update, show);
}

fn show(mut commands: Commands, session: Res<Session>, mut hub: ResMut<Hub>, lists: Query<Entity, With<Problems>>, mut seen: Local<Option<u64>>) {
    let version = session.service.version();
    if *seen == Some(version) {
        return;
    }
    *seen = Some(version);
    // The page shows the sources' states.
    hub.dirty = true;
    let view = session.service.view();
    let name = |dir: &std::path::Path| hub.entries.iter().find(|entry| eng_session::game::same(&entry.dir, dir)).and_then(|entry| entry.project.as_ref().ok()).map_or_else(|| dir.display().to_string(), |project| project.name.clone());
    let running = view.jobs.iter().find(|job| job.state == JobState::Running);
    let waiting = view.jobs.iter().filter(|job| job.state == JobState::Queued).count();
    let status = match (running, view.jobs.iter().rev().find(|job| job.over())) {
        (Some(job), _) => Some(format!("{}: {}{}{}", name(&job.project), job.title, if job.text.is_empty() { "...".to_owned() } else { format!(": {}", job.text) }, if waiting > 0 { format!(" ({waiting} more waiting)") } else { String::new() })),
        (None, Some(job)) if job.state == JobState::Failed => Some(format!("{}: {} failed", name(&job.project), job.title)),
        (None, Some(job)) => Some(format!("{}: {}", name(&job.project), if job.text.is_empty() { &job.title } else { &job.text })),
        (None, None) => None,
    };
    let cards: Vec<(String, String)> = view.problems.iter().map(|(dir, problem)| (format!("{}: {}", name(dir), problem.title), cut(&problem.text))).collect();
    if let Some(status) = status {
        hub.status = status;
    }
    let Ok(list) = lists.single() else { return };
    commands.entity(list).despawn_related::<Children>().with_children(|list| {
        if !cards.is_empty() {
            list.spawn(label(format!("Problems ({})", cards.len()), 16.0, PROBLEM));
        }
        for (title, text) in cards {
            let card = Node { padding: UiRect::all(Val::Px(8.0)), flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), flex_shrink: 0.0, ..default() };
            list.spawn((card, BackgroundColor(CARD))).with_children(|card| {
                card.spawn(label(title, 14.0, TEXT));
                card.spawn(label(text, 12.0, DIM));
            });
        }
    });
}

fn cut(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let more = if lines.len() > LINES { format!("\n... {} more lines (eng status)", lines.len() - LINES) } else { String::new() };
    format!("{}{more}", lines.iter().take(LINES).copied().collect::<Vec<_>>().join("\n"))
}
