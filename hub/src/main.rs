//! The hub: the game projects (folders with a `project.ron`) found under the hub's Cargo
//! workspace and the ones added by hand (`list`). Open takes a project into the hub's session
//! (`session`: from then on its sources are imported when they change, and the jobs and the
//! problems show here) and shows its page (`page`): its scenes and prefabs, each opened in
//! Blender and in the project's editor side by side by one button, new ones made from a
//! template, the editor alone, Blender installed when the machine has none, and the project's
//! own actions (play, build, send to a headset) with the devices connected. The session is
//! served to the editor, Blender and the `eng` command (`eng_session::bus`).
//!
//!   cargo run --manifest-path editor/Cargo.toml -p eng-hub [-- --root <folder to look for projects in>]
//!
//! `--session <project folder>` opens that project's page at once (repeatable: the others are
//! only taken into the session). `--shot <seconds>:<file.png>` (testing): the window off the
//! screen, a screenshot at that time, then the hub quits.

// A built editor is started by a double click: no console window beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod act;
mod devices;
mod list;
mod page;
mod projects;
mod session;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use bevy::prelude::*;
use eng_session::create::Kind;
use projects::{Entry, News};

const BACKGROUND: Color = Color::srgb(0.11, 0.11, 0.13);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Projects,
    /// The page of that entry.
    Project(usize),
}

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
    /// The page must be built again.
    dirty: bool,
    page: Page,
    /// The name typed for a new scene or prefab.
    name: String,
}

#[derive(Component, Clone, Copy)]
enum Does {
    Open(usize),
    Remove(usize),
    Add,
    Refresh,
    /// Back to the projects.
    Back,
    /// The project's editor alone.
    Editor,
    /// That source of the project in Blender and in the editor.
    Source(usize),
    New(Kind),
    /// The hub's own Blender.
    Install,
    /// That action of the project (`project.ron`).
    Run(usize),
    /// The switch of the project's action after an import.
    AfterImport,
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
    let root = eng_session::game::clean(&root);
    let added = projects::added();
    let entries = projects::all(&root, &added);
    let status = format!("{} project(s) under {}", entries.len(), root.display());
    let position = if shot.is_some() { bevy::window::WindowPosition::At(IVec2::new(-20_000, -20_000)) } else { default() };
    let window = Window { title: "Engine Hub".into(), resolution: (900, 640).into(), position, focused: shot.is_none(), ..default() };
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
        .insert_resource(Hub { root, added, entries, status, running: Vec::new(), dialog: None, dirty: true, page: Page::Projects, name: String::new() })
        .add_plugins((session::plugin, devices::plugin))
        .add_systems(Startup, (list::spawn, move |session: Res<session::Session>, mut hub: ResMut<Hub>| {
            for (index, dir) in watched.iter().enumerate() {
                match session.service.open(dir) {
                    Ok(()) if index == 0 => hub.page = hub.entries.iter().position(|entry| eng_session::game::same(&entry.dir, dir)).map_or(Page::Projects, Page::Project),
                    Ok(()) => {}
                    Err(error) => warn!("{}: {error}", dir.display()),
                }
            }
        }))
        .add_systems(Update, (act::press, act::type_name, act::poll, list::build, list::scroll).chain())
        .run()
}
