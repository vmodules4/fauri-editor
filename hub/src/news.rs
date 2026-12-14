//! What comes back from what the hub started: the file dialog's answer, the editors' output,
//! and the session's word that a new file is made (it is opened at once).

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::window::{Monitor, PrimaryMonitor};
use eng_session::Event;
use eng_session::game::same;
use serde_json::Value;

use crate::act::refresh;
use crate::projects::{self, News};
use crate::session::Session;
use crate::start::source;
use crate::{Hub, Page, Pick};

/// The folder dialog's answer, the editors' news and the session's.
pub fn poll(mut hub: ResMut<Hub>, session: Res<Session>, monitors: Query<&Monitor, With<PrimaryMonitor>>) {
    let picked = hub.dialog.as_ref().and_then(|(pick, dialog)| Some((*pick, dialog.lock().ok()?.try_recv().ok()?)));
    if let Some((pick, picked)) = picked {
        hub.dialog = None;
        let open = match hub.page {
            Page::Project(index) => hub.entries.get(index).map(|entry| entry.dir.clone()),
            Page::Projects => None,
        };
        match picked {
            Some(blender) if pick == Pick::Blender => {
                hub.status = match open.ok_or("open a project first".to_owned()).and_then(|dir| session.service.choose(&dir, &blender)) {
                    Ok(_) => format!("setting up {}...", blender.display()),
                    Err(error) => error,
                };
            }
            Some(dir) if dir.join(eng_editor_api::project::PROJECT_FILE).is_file() => {
                if !hub.added.contains(&dir) {
                    hub.added.push(dir);
                    projects::save_added(&hub.added);
                }
                refresh(&mut hub);
            }
            Some(dir) => hub.status = format!("{} has no {}", dir.display(), eng_editor_api::project::PROJECT_FILE),
            None => {}
        }
    }
    let mut status = None;
    hub.running.retain(|(name, news)| {
        let Ok(news) = news.lock() else { return false };
        while let Ok(item) = news.try_recv() {
            match item {
                News::Line(line) => status = Some(format!("{name}: {line}")),
                News::Ended(end) => {
                    status = Some(format!("{name}: the editor closed ({end})"));
                    return false;
                }
            }
        }
        true
    });
    if let Some(status) = status {
        hub.status = status;
    }
    // A file the session has just made is opened at once.
    let made: Vec<(PathBuf, Value)> = session.events().into_iter().filter_map(|envelope| match envelope.event {
        Event::Said { topic, data, .. } if topic == "created" => Some((envelope.project, data)),
        _ => None,
    }).collect();
    for (dir, data) in made {
        let Some(index) = hub.entries.iter().position(|entry| same(&entry.dir, &dir)) else { continue };
        if let (Some(blend), Some(target)) = (data.get("blend").and_then(Value::as_str), data.get("target").and_then(Value::as_str)) {
            source(&mut hub, &session, &monitors, index, Path::new(blend), target);
        }
    }
}
