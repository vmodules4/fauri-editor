//! The hub: the game projects (folders with a `project.ron`) added by hand (`home`, kept in
//! the hub's settings) and, with `--root`, the ones found under that folder. Open takes a project into the hub's session
//! (`session`: from then on its sources are imported when they change, and the jobs and the
//! problems show here) and shows its page (`page`), in sections: its scenes and its prefabs,
//! each opened in Blender and in the editor side by side by one button, new ones made from a
//! template; the project's own actions (play, build, send to a headset) with the devices
//! connected; the setup - the Blender in use, taken from the ones the machine has (only the
//! add-ons go into it) or downloaded by the hub; and the problems. The window is laid out in
//! `frame`, its pieces are the elements of `fauri_editor_ui`; the buttons act in `act`, which starts programs
//! through `start` and hears of them in `news`. The session is served to the editor, Blender
//! and the `fauri` command (`fauri_session::bus`). A newer hub is looked for and installed in
//! `updates`, shown by `update_view`.
//!
//!   cargo run --manifest-path editor/Cargo.toml -p fauri-hub [-- --root <folder to look for projects in>]
//!
//! `--session <project folder>` opens that project's page at once (repeatable: the others are
//! only taken into the session), `--section scenes|prefabs|run|setup|problems|texts` at that
//! section. `--shot <seconds>:<file.png>` (testing, repeatable): the window off the screen, a
//! screenshot at each of those times, then the hub quits. `--update`: a newer hub is installed
//! as soon as it is found and the hub starts again, as its button does. `--drive <file>`
//! (testing): the window off the screen, its buttons pressed by the script in that file
//! (`fauri_editor_ui::drive`). `--lang <id>`: the hub's language this time (`en`, `ru`, or
//! `qps-ploc` to see which words are not yet translatable); else the one picked on the
//! projects' page, else the system's.

// A built editor is started by a double click: no console window beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod act;
mod devices;
mod frame;
mod get;
mod home;
mod lang;
mod machine;
mod news;
mod page;
mod projects;
mod run_page;
mod session;
mod setup;
mod sources;
mod start;
mod texts;
mod update_view;
mod updates;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use bevy::prelude::*;
use fauri_session::create::Kind;
use projects::{Entry, News};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Projects,
    /// The page of that entry.
    Project(usize),
}

/// A project's page is in sections: the sidebar's items.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Section {
    #[default]
    Scenes,
    Prefabs,
    Run,
    Setup,
    Problems,
    /// The game's texts in its languages (`texts`).
    Texts,
}

/// What the open file dialog picks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Project,
    Blender,
    /// Where a project taken from Git goes.
    Place,
}

#[derive(Resource)]
struct Hub {
    /// Where projects are looked for besides the added ones (`--root`).
    root: Option<PathBuf>,
    added: Vec<PathBuf>,
    entries: Vec<Entry>,
    status: String,
    /// The editors started, by project name, and their news.
    running: Vec<(String, Mutex<Receiver<News>>)>,
    /// The open file dialog's answer.
    dialog: Option<(Pick, Mutex<Receiver<Option<PathBuf>>>)>,
    /// The page must be built again.
    dirty: bool,
    page: Page,
    section: Section,
    /// The windows started and not there yet (`start`): the status line turns its spinner.
    waits: Vec<start::Wait>,
}

#[derive(Clone, Copy)]
enum Does {
    Open(usize),
    Remove(usize),
    Add,
    Refresh,
    /// The card that makes a new game: shown, or put away.
    NewGame,
    /// The card that gets a project from Git: shown, or put away.
    Get,
    /// The folder it goes into, picked.
    GetPlace,
    /// The repository at the typed address downloaded, or the game of the typed name made.
    GetNow,
    /// Back to the projects.
    Back,
    /// That section of the project's page.
    Go(Section),
    /// The editor alone.
    Editor,
    /// That source of the project in Blender and in the editor.
    Source(usize),
    /// That source in the editor alone.
    View(usize),
    New(Kind),
    /// The hub's own Blender, downloaded.
    Install,
    /// The newer hub that was found: downloaded, put in place, and the hub started again.
    Update,
    /// The hub started again, to run the version just put in place.
    Restart,
    /// Not now: the banner goes, the sidebar keeps saying it.
    Later,
    /// Look for a newer hub now.
    Check,
    /// The newer version's page, in the browser.
    Notes,
    /// The hub's own compiler, downloaded.
    InstallCompiler,
    /// The project's desktop build; `true`: and the game started.
    Desktop(bool),
    /// The game built before, started.
    Play,
    /// The built game's folder, shown in the system's file manager.
    Folder,
    /// That Blender of the ones found (`machine`): only the add-ons go into it.
    Use(usize),
    /// A Blender picked as a file.
    Pick,
    /// Search the disks for Blenders unpacked by hand.
    Find,
    /// That action of the project (`project.ron`).
    Run(usize),
    /// The switch of the project's action after an import.
    AfterImport,
    /// That button of the Texts section.
    Texts(texts::Act),
    /// The next language of the hub and the editor: the system's, then each one in turn.
    Lang,
}

fn main() -> AppExit {
    let mut args = std::env::args().skip(1);
    let mut root: Option<PathBuf> = None;
    let mut shots: Vec<(f32, String)> = Vec::new();
    let mut watched: Vec<PathBuf> = Vec::new();
    let mut section: Option<Section> = None;
    let mut update_at_once = false;
    let mut drive: Option<PathBuf> = None;
    let mut lang: Option<String> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => root = args.next().map(PathBuf::from).or(root),
            "--session" => watched.extend(args.next().map(PathBuf::from)),
            "--section" => section = args.next().and_then(|name| [("scenes", Section::Scenes), ("prefabs", Section::Prefabs), ("run", Section::Run), ("setup", Section::Setup), ("problems", Section::Problems), ("texts", Section::Texts)].into_iter().find(|(word, _)| *word == name).map(|(_, section)| section)),
            "--drive" => drive = args.next().map(PathBuf::from),
            "--update" => update_at_once = true,
            "--lang" | "--ui-lang" => lang = args.next(),
            "--shot" => shots.extend(args.next().and_then(|text| text.split_once(':').and_then(|(at, file)| Some((at.parse::<f32>().ok()?, file.to_owned()))))),
            _ => eprintln!("unknown argument {arg}"),
        }
    }
    fauri_editor_ui::words::start(lang.as_deref(), projects::lang_file().as_deref());
    let root = root.map(|root| fauri_session::game::clean(&root));
    let added = projects::added();
    let entries = projects::all(root.as_deref(), &added);
    let status = projects::count(&entries, root.as_deref());
    let hidden = !shots.is_empty() || drive.is_some();
    let position = if !hidden { default() } else { bevy::window::WindowPosition::At(IVec2::new(-20_000, -20_000)) };
    let window = Window { title: "Fauri Hub".into(), resolution: (1040, 680).into(), position, focused: !hidden, ..default() };
    shots.sort_by(|one, other| one.0.total_cmp(&other.0));
    let last = shots.last().map(|shot| shot.0);
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .add_systems(Update, move |time: Res<Time>, mut commands: Commands, mut exit: MessageWriter<AppExit>, mut taken: Local<usize>| {
            let Some(last) = last else { return };
            if let Some((_, file)) = shots.get(*taken).filter(|shot| time.elapsed_secs() > shot.0) {
                *taken += 1;
                commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(file.clone()));
            } else if time.elapsed_secs() > last + 1.0 {
                exit.write(AppExit::Success);
            }
        })
        .insert_resource(ClearColor(fauri_editor_ui::theme::BACKGROUND))
        .insert_resource(Hub { root, added, entries, status, running: Vec::new(), dialog: None, dirty: true, page: Page::Projects, section: section.unwrap_or_default(), waits: Vec::new() })
        .add_plugins((fauri_editor_ui::Kit::<Does>::default(), get::plugin, session::plugin, devices::plugin, machine::plugin, updates::plugin, texts::plugin))
        .add_systems(PreStartup, move |mut updates: ResMut<updates::Updates>| updates.at_once = update_at_once)
        .add_systems(Startup, (frame::spawn, move |session: Res<session::Session>, mut hub: ResMut<Hub>| {
            for (index, dir) in watched.iter().enumerate() {
                match session.service.open(dir) {
                    Ok(()) if index == 0 => {
                        hub.page = hub.entries.iter().position(|entry| fauri_session::game::same(&entry.dir, dir)).map_or(Page::Projects, Page::Project);
                        hub.status = format!("{}: its sources are watched and imported when they change", dir.display());
                    }
                    Ok(()) => {}
                    Err(error) => warn!("{}: {error}", dir.display()),
                }
            }
        }))
        .add_systems(Update, (act::press, act::typed, news::poll, start::waited, frame::build, frame::status).chain().after(fauri_editor_ui::Heard));
    if let Some(file) = drive {
        fauri_editor_ui::drive::plugin(&mut app, file);
    }
    app.run()
}
