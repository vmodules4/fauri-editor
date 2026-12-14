//! What the buttons and the keyboard do, and what comes back from the programs started: the
//! folder dialog's answer, the editors' output, the session's word that a new file is made.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::{Monitor, PrimaryMonitor};
use eng_session::Event;
use eng_session::game::same;
use eng_session::launch::{self, Rect};
use serde_json::{Value, json};

use crate::projects::{self, News};
use crate::session::Session;
use crate::{Does, Hub, Page};

/// The taskbar's share of the screen, left free below the two windows.
const TASKBAR: u32 = 48;

fn refresh(hub: &mut Hub) {
    hub.entries = projects::all(&hub.root, &hub.added);
    hub.dirty = true;
}

/// The left and the right half of the screen (in its pixels), the screen's height and its
/// scale; none when the screen is not known.
fn halves(monitors: &Query<&Monitor, With<PrimaryMonitor>>) -> Option<(Rect, Rect, u32, f64)> {
    let monitor = monitors.iter().next()?;
    let (width, height) = (monitor.physical_width / 2, monitor.physical_height.saturating_sub(TASKBAR));
    let left = Rect { x: 0, y: 0, width, height };
    Some((left, Rect { x: width as i32, ..left }, monitor.physical_height, monitor.scale_factor))
}

/// Starts the entry's editor; `file`: opened in it; `at`: its window's place.
fn editor(hub: &mut Hub, index: usize, file: Option<&str>, at: Option<(Rect, f64)>) {
    let Some(entry) = hub.entries.get(index) else { return };
    let name = entry.project.as_ref().map(|project| project.name.clone()).unwrap_or_default();
    let mut args: Vec<String> = file.into_iter().flat_map(|file| ["--open".to_owned(), file.to_owned()]).collect();
    if let Some((rect, scale)) = at {
        // The window's size is asked in points, its place in pixels.
        let size = format!("{}x{}", (f64::from(rect.width) / scale) as u32, (f64::from(rect.height) / scale) as u32);
        args.extend(["--window-at".to_owned(), format!("{},{}", rect.x, rect.y), "--windowed".to_owned(), size]);
    }
    if launch::unattended() {
        args.extend(["--background", "--mute", "--session"].map(str::to_owned));
    }
    match projects::open(entry, &args) {
        Ok(news) => {
            hub.status = format!("{name}: starting the editor (the first time it is built, which takes a while)...");
            hub.running.push((name, Mutex::new(news)));
        }
        Err(error) => hub.status = format!("{name}: {error}"),
    }
}

/// A source in Blender (the left half of the screen) and in the project's editor (the right
/// half): the open editor is told to show it, else one is started on it.
fn source(hub: &mut Hub, session: &Session, monitors: &Query<&Monitor, With<PrimaryMonitor>>, index: usize, blend: &Path, target: &str) {
    let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { return };
    let halves = halves(monitors);
    if let Err(error) = launch::blender(blend, halves.map(|(left, _, height, _)| (left, height))) {
        hub.status = error;
        return;
    }
    if session.service.has_client(&dir, "editor") {
        session.service.say(&dir, 0, "hub", "open", json!({ "file": target }));
        hub.status = format!("{target}: opened in Blender and in the editor");
    } else {
        editor(hub, index, Some(target), halves.map(|(_, right, _, scale)| (right, scale)));
    }
}

pub fn press(buttons: Query<(&Interaction, &Does), Changed<Interaction>>, mut hub: ResMut<Hub>, session: Res<Session>, monitors: Query<&Monitor, With<PrimaryMonitor>>) {
    for (interaction, does) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let project = match hub.page {
            Page::Project(index) => hub.entries.get(index).map(|entry| (index, entry.dir.clone())),
            Page::Projects => None,
        };
        match (*does, project) {
            (Does::Open(index), _) => {
                let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { continue };
                // Its sources are watched from now on, whatever is opened.
                match session.service.open(&dir) {
                    Ok(()) => hub.page = Page::Project(index),
                    Err(error) => hub.status = error,
                }
                hub.dirty = true;
            }
            (Does::Back, _) => (hub.page, hub.dirty) = (Page::Projects, true),
            (Does::Editor, Some((index, _))) => editor(&mut hub, index, None, None),
            (Does::Source(at), Some((index, dir))) => {
                if let Some(found) = session.service.sources(&dir).get(at).cloned() {
                    source(&mut hub, &session, &monitors, index, &found.blend, &found.target);
                }
            }
            (Does::New(kind), Some((_, dir))) => {
                let name = hub.name.trim().to_owned();
                match session.service.create(&dir, kind, &name) {
                    Ok(_) => (hub.status, hub.name) = (format!("making the {} {name}...", kind.word()), String::new()),
                    Err(error) => hub.status = if name.is_empty() { format!("type the new {}'s name first", kind.word()) } else { error },
                }
                hub.dirty = true;
            }
            (Does::Install, Some((_, dir))) => {
                hub.status = match session.service.install(&dir) {
                    Ok(_) => "installing Blender...".to_owned(),
                    Err(error) => error,
                };
            }
            (Does::Run(at), Some((index, dir))) => {
                let Some(action) = hub.entries.get(index).and_then(|entry| entry.project.as_ref().ok()).and_then(|project| project.actions.get(at)).map(|action| action.name.clone()) else { continue };
                // An unattended run must not put a window on the screen.
                let more: Vec<String> = if launch::unattended() { ["--background", "--mute", "--exit-after", "20"].map(str::to_owned).to_vec() } else { Vec::new() };
                hub.status = match session.service.run(&dir, &action, &more) {
                    Ok(_) => format!("{action}..."),
                    Err(error) => error,
                };
            }
            (Does::AfterImport, Some((_, dir))) => {
                let on = !session.service.after_import(&dir);
                if let Err(error) = session.service.set_after_import(&dir, on) {
                    hub.status = error;
                }
                hub.dirty = true;
            }
            (Does::Remove(index), _) => {
                let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { continue };
                hub.added.retain(|added| *added != dir);
                projects::save_added(&hub.added);
                refresh(&mut hub);
            }
            (Does::Add, _) if hub.dialog.is_none() => {
                let (send, answer) = std::sync::mpsc::channel();
                std::thread::spawn(move || send.send(rfd::FileDialog::new().set_title("A project folder (with a project.ron)").pick_folder()));
                hub.dialog = Some(Mutex::new(answer));
            }
            (Does::Refresh, _) => refresh(&mut hub),
            _ => {}
        }
    }
}

/// On a project's page the keyboard types the new file's name.
pub fn type_name(mut keys: MessageReader<KeyboardInput>, mut hub: ResMut<Hub>) {
    for key in keys.read() {
        if key.state != ButtonState::Pressed || hub.page == Page::Projects {
            continue;
        }
        match &key.logical_key {
            Key::Backspace => {
                hub.name.pop();
            }
            Key::Space => hub.name.push('_'),
            Key::Character(text) => {
                let typed = text.chars().filter_map(|c| match c {
                    'a'..='z' | '0'..='9' | '_' => Some(c),
                    'A'..='Z' => Some(c.to_ascii_lowercase()),
                    '-' => Some('_'),
                    _ => None,
                });
                hub.name.extend(typed);
            }
            _ => continue,
        }
        hub.name.truncate(48);
        hub.dirty = true;
    }
}

/// The folder dialog's answer, the editors' news and the session's.
pub fn poll(mut hub: ResMut<Hub>, session: Res<Session>, monitors: Query<&Monitor, With<PrimaryMonitor>>) {
    let picked = hub.dialog.as_ref().and_then(|dialog| dialog.lock().ok()?.try_recv().ok());
    if let Some(picked) = picked {
        hub.dialog = None;
        match picked {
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
