//! The two ways to get a project that is not on this machine: "New game" makes one from the
//! engine's template (`fauri_session::template`), "Get from Git" downloads a repository by its
//! address (`fauri_session::clone`). Each is a card with a field, then a bar while it is done on
//! a thread of its own; the project is then in the list. It goes into the hub's root, else beside the last project added, else into `Fauri`
//! of the person's own folder; another place is picked with a button.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use fauri_editor_ui::{Accepts, Add, Button, Card, Field, Fields, Pressed, Progress, Tasks, Tone, Typed};
use fauri_session::step::Say;
use fauri_session::{Step, clone, template};

use crate::{Does, Hub, Pick, projects};

/// The fields, and the task of the bar.
const ADDRESS: &str = "address";
const GAME: &str = "game";
const TASK: &str = "get";

/// Which card is on the page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Git,
    New,
}

impl Form {
    fn field(self) -> &'static str {
        match self {
            Form::Git => ADDRESS,
            Form::New => GAME,
        }
    }
}

#[derive(Default)]
struct Shared {
    step: Option<Step>,
    done: Option<Result<PathBuf, String>>,
}

#[derive(Resource, Default)]
pub struct Get {
    open: Option<Form>,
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
        list.add(Card::new(if get.open == Some(Form::New) { format!("Making {name}") } else { format!("Getting {name}") }).line(format!("Into {}", get.place.display())).task(TASK));
        return;
    }
    let Some(form) = get.open else { return };
    let (title, line, close, field, button) = match form {
        Form::Git => ("Get a project from Git", "Paste its repository's address.", Does::Get, Field::new(ADDRESS, "https://... (Ctrl+V pastes)", Accepts::Line), "Download"),
        Form::New => ("New game", "A small game to start from, for this computer and a Quest. Type its name.", Does::NewGame, Field::new(GAME, "my_game", Accepts::Name), "Create"),
    };
    let card = Card::new(title).line(format!("{line} Its folder goes into {}", get.place.display())).edge(Tone::Accent);
    list.add(card.end(Button::quiet("Another folder...", Does::GetPlace)).end(Button::quiet("Close", close)));
    list.spawn(fauri_editor_ui::theme::row()).with_children(|row| {
        row.add(field.width(520.0)).add(Button::main(button, Does::GetNow));
    });
    if let Some(why) = &get.failed {
        list.add(Card::new(if form == Form::New { "It was not made" } else { "It was not downloaded" }).line(why.clone()).edge(Tone::Bad));
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Get>().add_systems(Update, (act, follow).chain().after(fauri_editor_ui::Heard));
}

fn act(mut pressed: MessageReader<Pressed<Does>>, mut typed: MessageReader<Typed>, mut get: ResMut<Get>, mut hub: ResMut<Hub>, mut fields: ResMut<Fields>) {
    let mut now = typed.read().any(|typed| [ADDRESS, GAME].contains(&typed.field) && typed.entered);
    for Pressed(does) in pressed.read() {
        match does {
            Does::Get | Does::NewGame if !get.busy() => {
                let form = if matches!(does, Does::Get) { Form::Git } else { Form::New };
                (get.open, get.failed) = (Some(form).filter(|form| get.open != Some(*form)), None);
                fields.clear(form.field());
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
    let Some(form) = get.open.filter(|_| now && !get.busy()) else { return };
    let typed = fields.text(form.field()).trim().to_owned();
    hub.dirty = true;
    let name = match form {
        Form::Git => clone::name(&typed).ok_or_else(|| "Type the repository's address first: https://host/team/project.git".to_owned()),
        Form::New if typed.is_empty() => Err("Type the game's name first.".to_owned()),
        Form::New => template::Names::of(&typed).map(|names| names.package),
    };
    let name = match name {
        Ok(name) => name,
        Err(why) => {
            get.failed = Some(why);
            return;
        }
    };
    hub.status = if form == Form::New { format!("making {name}...") } else { format!("getting {name}...") };
    (get.working, get.failed) = (Some(name.clone()), None);
    let (shared, parent) = (get.shared.clone(), get.place.clone());
    std::thread::spawn(move || {
        let tell = |set: &dyn Fn(&mut Shared)| {
            if let Ok(mut shared) = shared.lock() {
                set(&mut shared);
            }
        };
        let mut say = |step: Step| tell(&|shared| shared.step = Some(step.clone()));
        let done = match form {
            Form::Git => clone::clone(&typed, &parent, &mut say),
            Form::New => create(&parent.join(&name), &mut say),
        };
        tell(&|shared| shared.done = Some(done.clone()));
    });
}

/// A new game in `dir`, with the types Blender's add-on offers.
fn create(dir: &Path, say: Say) -> Result<PathBuf, String> {
    say(Step::unknown("Writing the files"));
    let game = template::write(dir, None)?;
    say(Step::unknown("Listing the component types for Blender"));
    // Without them the game still runs: the editor writes them when it opens the project.
    if let Err(error) = template::types(&game) {
        warn!("{error}");
    }
    Ok(game.dir)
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
            fields.clear(ADDRESS);
            fields.clear(GAME);
            get.open = None;
            hub.status = format!("{name} is here");
            crate::act::refresh(&mut hub);
        }
        Ok(dir) => get.failed = Some(format!("{} has no {}: it is in the folder, but it is no project of the engine", dir.display(), fauri_editor_api::project::PROJECT_FILE)),
        Err(why) => get.failed = Some(why),
    }
    hub.dirty = true;
}
