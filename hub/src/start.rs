//! What the hub starts: the editor (alone, or on a file), Blender and the editor together on a
//! source - on Windows as one window, the editor's inside Blender's (the add-on keeps an area
//! for it, `--dock`), elsewhere side by side - and the file dialog. An editor that is already open on the project is told
//! what to show instead of being started again. A window started takes seconds to show: until
//! it joins the session ([`Wait`]) the status line turns its spinner.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use bevy::prelude::*;
use bevy::window::{Monitor, PrimaryMonitor};
use fauri_session::Topic;
use fauri_session::launch::{self, Rect};

use crate::projects;
use crate::session::Session;
use crate::{Hub, Pick};

/// The taskbar's share of the screen, left free below the two windows.
const TASKBAR: u32 = 48;

/// A window that was started and has not joined the project's session yet.
pub struct Wait {
    dir: PathBuf,
    /// The role it joins as: `editor`, `blender`.
    role: &'static str,
    /// Seconds it is still waited for (it may never join: an add-on switched off).
    left: f32,
}

/// How long a started window is waited for.
const PATIENCE: f32 = 40.0;

/// Forgets the windows that have joined the session, and the ones waited for too long.
pub fn waited(time: Res<Time>, session: Res<Session>, mut hub: ResMut<Hub>) {
    if hub.waits.is_empty() {
        return;
    }
    let passed = time.delta_secs();
    hub.waits.retain_mut(|wait| {
        wait.left -= passed;
        wait.left > 0.0 && !session.service.has_client(&wait.dir, wait.role)
    });
}

/// The left and the right half of the screen (in its pixels), the screen's height and its
/// scale; none when the screen is not known.
fn halves(monitors: &Query<&Monitor, With<PrimaryMonitor>>) -> Option<(Rect, Rect, u32, f64)> {
    let monitor = monitors.iter().next()?;
    let (width, height) = (monitor.physical_width / 2, monitor.physical_height.saturating_sub(TASKBAR));
    let left = Rect { x: 0, y: 0, width, height };
    Some((left, Rect { x: width as i32, ..left }, monitor.physical_height, monitor.scale_factor))
}

/// Starts the entry's editor; `file`: opened in it; `at`: its window's place; `dock`: it
/// waits hidden for a place inside Blender's window.
pub fn editor(hub: &mut Hub, index: usize, file: Option<&str>, at: Option<(Rect, f64)>, dock: bool) {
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
    if dock {
        args.push("--dock".to_owned());
    }
    match projects::open(entry, &args) {
        Ok(news) => {
            hub.status = format!("{name}: starting the editor...");
            hub.waits.push(Wait { dir: entry.dir.clone(), role: "editor", left: PATIENCE });
            hub.running.push((name, Mutex::new(news)));
        }
        Err(error) => hub.status = format!("{name}: {error}"),
    }
}

/// A file of the project in the editor alone: the open editor is told to show it, else one is
/// started on it.
pub fn view(hub: &mut Hub, session: &Session, index: usize, target: &str) {
    let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { return };
    if session.service.has_client(&dir, "editor") {
        session.service.say(&dir, 0, "hub", Topic::Open { file: target.to_owned() });
        hub.status = format!("{target}: shown in the open editor");
    } else {
        editor(hub, index, Some(target), None, false);
    }
}

/// Opens the file dialog on a thread of its own; `poll` takes its answer.
pub fn ask(hub: &mut Hub, pick: Pick) {
    if hub.dialog.is_some() {
        return;
    }
    let (send, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let dialog = rfd::FileDialog::new();
        send.send(match pick {
            Pick::Project => dialog.set_title("A project folder (with a project.ron)").pick_folder(),
            Pick::Place => dialog.set_title("The folder to put the project in").pick_folder(),
            Pick::Blender => dialog.set_title("Blender's program (blender.exe)").add_filter("Blender", &["exe", ""]).pick_file(),
        })
    });
    hub.dialog = Some((pick, Mutex::new(answer)));
}

/// A source in Blender and in the editor: the open editor is told to show it, else one is
/// started on it. On Windows Blender takes the whole screen and the editor's window goes
/// inside it; elsewhere Blender takes the left half of the screen and the editor the right.
pub fn source(hub: &mut Hub, session: &Session, monitors: &Query<&Monitor, With<PrimaryMonitor>>, index: usize, blend: &Path, target: &str) {
    let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { return };
    let halves = halves(monitors);
    let inside = cfg!(windows);
    let whole = |left: Rect| if inside { Rect { width: left.width * 2, ..left } } else { left };
    if let Err(error) = launch::blender(blend, halves.map(|(left, _, height, _)| (whole(left), height))) {
        hub.status = error;
        return;
    }
    hub.waits.push(Wait { dir: dir.clone(), role: "blender", left: PATIENCE });
    if session.service.has_client(&dir, "editor") {
        session.service.say(&dir, 0, "hub", Topic::Open { file: target.to_owned() });
        hub.status = format!("{target}: starting Blender; the open editor shows it");
    } else {
        editor(hub, index, Some(target), halves.map(|(_, right, _, scale)| (right, scale)), inside);
    }
}

