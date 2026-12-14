//! The hub: the game projects (folders with a `project.ron`) found under the hub's
//! Cargo workspace and the ones added by hand (`list`); Open starts the project's editor
//! (`projects`) and takes the project into the hub's session (`session`): from then on its
//! sources are imported when they change, and the jobs and the problems show here. The
//! session is served to the editor, Blender and the `eng` command (`eng_session::bus`).
//!
//!   cargo run --manifest-path editor/Cargo.toml -p eng-hub [-- --root <folder to look for projects in>]
//!
//! `--session <project folder>` takes that project into the session at once, without its
//! editor (repeatable). `--shot <seconds>:<file.png>` (testing): the window off the screen, a
//! screenshot at that time, then the hub quits.

// A built editor is started by a double click: no console window beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod list;
mod projects;
mod session;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use bevy::prelude::*;
use projects::{Entry, News};

const BACKGROUND: Color = Color::srgb(0.11, 0.11, 0.13);

#[derive(Resource)]
struct Hub {
    root: PathBuf,
    added: Vec<PathBuf>,
    entries: Vec<Entry>,
    status: String,
    /// The editors started, by project name, and their news.
    running: Vec<(String, Mutex<Receiver<News>>)>,
    /// The open folder dialog's answer.
    dialog: Option<Mutex<Receiver<Option<PathBuf>>>>,
    /// The list must be built again.
    dirty: bool,
}

#[derive(Component, Clone, Copy)]
enum Does {
    Open(usize),
    Remove(usize),
    Add,
    Refresh,
}

fn main() -> AppExit {
    let mut args = std::env::args().skip(1);
    let mut root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let mut shot: Option<(f32, String)> = None;
    let mut watched: Vec<PathBuf> = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => root = args.next().map(PathBuf::from).unwrap_or(root),
            "--session" => watched.extend(args.next().map(PathBuf::from)),
            "--shot" => shot = args.next().and_then(|text| text.split_once(':').and_then(|(at, file)| Some((at.parse().ok()?, file.to_owned())))),
            _ => eprintln!("unknown argument {arg}"),
        }
    }
    let root = root.canonicalize().map(|path| PathBuf::from(path.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(root);
    let added = projects::added();
    let entries = projects::all(&root, &added);
    let status = format!("{} project(s) under {}", entries.len(), root.display());
    let position = if shot.is_some() { bevy::window::WindowPosition::At(IVec2::new(-20_000, -20_000)) } else { default() };
    let window = Window { title: "Engine Hub".into(), resolution: (900, 600).into(), position, focused: shot.is_none(), ..default() };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .add_systems(Update, move |time: Res<Time>, mut commands: Commands, mut exit: MessageWriter<AppExit>, mut taken: Local<bool>| {
            let Some((at, file)) = &shot else { return };
            if !*taken && time.elapsed_secs() > *at {
                *taken = true;
                commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(file.clone()));
            } else if *taken && time.elapsed_secs() > at + 1.0 {
                exit.write(AppExit::Success);
            }
        })
        .insert_resource(ClearColor(BACKGROUND))
        .insert_resource(Hub { root, added, entries, status, running: Vec::new(), dialog: None, dirty: true })
        .add_plugins(session::plugin)
        .add_systems(Startup, move |session: Res<session::Session>| {
            for dir in &watched {
                if let Err(error) = session.0.open(dir) {
                    warn!("{}: {error}", dir.display());
                }
            }
        })
        .add_systems(Startup, list::spawn)
        .add_systems(Update, (press, poll, list::build).chain())
        .run()
}

fn press(buttons: Query<(&Interaction, &Does), Changed<Interaction>>, mut hub: ResMut<Hub>, session: Res<session::Session>) {
    for (interaction, does) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *does {
            Does::Open(index) => {
                let Some(entry) = hub.entries.get(index) else { continue };
                let name = entry.project.as_ref().map(|project| project.name.clone()).unwrap_or_default();
                match projects::open(entry) {
                    Ok(news) => {
                        // Its sources are watched from now on, whatever the editor does.
                        if let Err(error) = session.0.open(&entry.dir) {
                            warn!("{name}: {error}");
                        }
                        hub.status = format!("{name}: starting the editor (the first time it is built, which takes a while)...");
                        hub.running.push((name, Mutex::new(news)));
                    }
                    Err(error) => hub.status = format!("{name}: {error}"),
                }
            }
            Does::Remove(index) => {
                let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { continue };
                hub.added.retain(|added| *added != dir);
                projects::save_added(&hub.added);
                refresh(&mut hub);
            }
            Does::Add if hub.dialog.is_none() => {
                let (send, answer) = std::sync::mpsc::channel();
                std::thread::spawn(move || send.send(rfd::FileDialog::new().set_title("A project folder (with a project.ron)").pick_folder()));
                hub.dialog = Some(Mutex::new(answer));
            }
            Does::Add => {}
            Does::Refresh => refresh(&mut hub),
        }
    }
}

fn refresh(hub: &mut Hub) {
    hub.entries = projects::all(&hub.root, &hub.added);
    hub.dirty = true;
}

/// The folder dialog's answer and the editors' news.
fn poll(mut hub: ResMut<Hub>) {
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
}
