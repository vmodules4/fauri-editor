//! "Get from Git": a project's repository, by its address, into a folder of this machine
//! (`fauri_session::clone`, on a thread of its own), with its bar; the project is then in the
//! list. It goes into the hub's root, else beside the last project added, else into `Fauri`
//! of the person's own folder; another place is picked with a button.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use fauri_editor_ui::{Accepts, Add, Button, Card, Field, Fields, Pressed, Progress, Tasks, Tone, Typed};
use fauri_session::{Step, clone};

use crate::{Does, Hub, Pick, projects};

/// The address' field, and the task of its bar.
pub const FIELD: &str = "address";
const TASK: &str = "get";

#[derive(Default)]
struct Shared {
    step: Option<Step>,
    done: Option<Result<PathBuf, String>>,
}

#[derive(Resource, Default)]
pub struct Get {
    /// The card is on the page.
    pub open: bool,
    /// The folder the project's folder goes into, once picked by hand.
    pub parent: Option<PathBuf>,
    place: PathBuf,
    working: Option<String>,
    failed: Option<String>,
    shared: Arc<Mutex<Shared>>,
}

impl Get {
    pub fn busy(&self) -> bool {
        self.working.is_some()
    }
}

/// Where a project goes when nobody said where.
fn place(get: &Get, hub: &Hub) -> PathBuf {
    let home = || std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|home| PathBuf::from(home).join("Fauri"));
    let beside = || hub.added.last().and_then(|dir| dir.parent()).map(PathBuf::from);
    get.parent.clone().or_else(|| hub.root.clone()).or_else(beside).or_else(home).unwrap_or_default()
}

pub fn fill(list: &mut ChildSpawnerCommands, get: &Get) {
    if let Some(name) = &get.working {
        list.add(Card::new(format!("Getting {name}")).line(format!("Into {}", get.place.display())).task(TASK));
        return;
    }
    if !get.open {
        return;
    }
    let card = Card::new("Get a project from Git").line(format!("Its repository's address; the project goes into {}", get.place.display()));
    list.add(card.edge(Tone::Accent).end(Button::quiet("Another folder...", Does::GetPlace)).end(Button::quiet("Close", Does::Get)));
    list.spawn(fauri_editor_ui::theme::row()).with_children(|row| {
        row.add(Field::new(FIELD, "https://... (Ctrl+V pastes)", Accepts::Line).width(520.0)).add(Button::main("Download", Does::GetNow));
    });
    if let Some(why) = &get.failed {
        list.add(Card::new("It was not downloaded").line(why.clone()).edge(Tone::Bad));
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Get>().add_systems(Update, (act, follow).chain().after(fauri_editor_ui::Heard));
}

fn act(mut pressed: MessageReader<Pressed<Does>>, mut typed: MessageReader<Typed>, mut get: ResMut<Get>, mut hub: ResMut<Hub>, fields: Res<Fields>) {
    let mut now = typed.read().any(|typed| typed.field == FIELD && typed.entered);
    for Pressed(does) in pressed.read() {
        match does {
            Does::Get if !get.busy() => {
                (get.open, get.failed) = (!get.open, None);
                hub.dirty = true;
            }
            Does::GetPlace => crate::start::ask(&mut hub, Pick::Place),
            Does::GetNow => now = true,
            _ => {}
        }
    }
    let here = place(&get, &hub);
    if get.place != here && !get.busy() {
        get.place = here;
        hub.dirty = true;
    }
    if !now || get.busy() {
        return;
    }
    let url = fields.text(FIELD).trim().to_owned();
    hub.dirty = true;
    let Some(name) = clone::name(&url) else {
        get.failed = Some("Type the repository's address first: https://host/team/project.git".to_owned());
        return;
    };
    hub.status = format!("getting {name}...");
    (get.working, get.failed) = (Some(name), None);
    let (shared, parent) = (get.shared.clone(), get.place.clone());
    std::thread::spawn(move || {
        let tell = |set: &dyn Fn(&mut Shared)| {
            if let Ok(mut shared) = shared.lock() {
                set(&mut shared);
            }
        };
        let done = clone::clone(&url, &parent, &mut |step| tell(&|shared| shared.step = Some(step.clone())));
        tell(&|shared| shared.done = Some(done.clone()));
    });
}

fn follow(mut get: ResMut<Get>, mut hub: ResMut<Hub>, mut tasks: ResMut<Tasks>, mut fields: ResMut<Fields>) {
    if !get.busy() {
        return;
    }
    let (step, done) = get.shared.lock().map(|mut shared| (shared.step.take(), shared.done.take())).unwrap_or_default();
    if let Some(step) = step {
        tasks.set(TASK, Progress::new(step.text, step.part));
    }
    let Some(done) = done else { return };
    tasks.end(TASK);
    let name = get.working.take().unwrap_or_default();
    match done {
        Ok(dir) if dir.join(fauri_editor_api::project::PROJECT_FILE).is_file() => {
            let found = hub.root.as_ref().is_some_and(|root| dir.starts_with(root));
            if !found && !hub.added.contains(&dir) {
                hub.added.push(dir);
                projects::save_added(&hub.added);
            }
            fields.clear(FIELD);
            get.open = false;
            hub.status = format!("{name} is here");
            crate::act::refresh(&mut hub);
        }
        Ok(dir) => get.failed = Some(format!("{} has no {}: it is in the folder, but it is no project of the engine", dir.display(), fauri_editor_api::project::PROJECT_FILE)),
        Err(why) => get.failed = Some(why),
    }
    hub.dirty = true;
}
