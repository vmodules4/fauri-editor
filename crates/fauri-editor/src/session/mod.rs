//! The editor as a client of the project's session (`fauri_session::bus`, served by the hub or
//! `fauri serve`): it hears what the hub and Blender say to the project's windows, and says what
//! is selected and looked at here. With no session the editor works alone and looks for one
//! again every few seconds.
//!
//! * `open` (`file`: an asset path): show that scene or prefab - the hub's page opens a file in
//!   Blender and here at once;
//! * `select` (`file`, `ids`): the object selected in Blender is selected here, and the entity
//!   selected here is said to Blender - by the lasting ids (`fauri_scene::SourceId`) of the open
//!   file's own entities (what is inside a prefab's instance stands for the instance);
//! * `camera` (`file`, `position`, `rotation`): Blender's view is followed, and the camera
//!   moved here is said to Blender, whose view follows - while the switch "Camera link" is on;
//! * `shows` (`file`, `fresh`, `fov`): what is open here and the camera's vertical angle, said
//!   when the file changes and every two seconds, so a Blender with that file knows its editor
//!   is there and looks through the same lens (`fresh`: just connected);
//! * `dock` (`file`, `hwnd`, `rect`, `holes`, `hidden`): the place Blender keeps for this
//!   window inside its own (`crate::dock`); no `rect`: hidden (Blender's layout without the
//!   view), or a window of its own;
//! * `layout` (`file`, `to`): Alt+F7 here asks Blender for its next layout of the view;
//! * `key` (`file`, `ids`, `key`): the Inspector's key field asks Blender to give that object's
//!   label the key (`crate::texts`); Blender keeps it, and its next save exports it;
//! * Enter ("Blender" in the toolbar) asks the session to show the selected entity in Blender:
//!   the file it is made in - the prefab's for what is inside an instance - is opened there
//!   and the object selected.
//!
//! An unattended editor (`--background`, `--registry`) does not connect - nothing must change
//! what it shows - unless `--session` asks for it.

mod say;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::prelude::*;
use fauri_scene::{IsA, SourceId};
use fauri_session::bus::{Client, Sender};
use fauri_session::{Event, Job, JobState, Request, Topic};

use crate::dock::{Dock, Place, Wanted};
use crate::{Act, EditorToggleApp, EditorToggles, open::Opened};

pub(crate) const LINK: &str = "Camera link";

#[derive(Resource)]
pub(crate) struct Link {
    /// What the session's other clients said.
    heard: Mutex<Receiver<Topic>>,
    /// The way to say something, while a session is there.
    out: Arc<Mutex<Option<Sender>>>,
    /// The selection taken from the session: not said back.
    told: Option<Option<Entity>>,
    /// The camera as Blender has it: heard from it, or said to it.
    pose: Option<Transform>,
    /// The camera was moved here and Blender has not been told yet.
    moved: bool,
    /// A session was there at the last look.
    linked: bool,
    /// The file last said as open here.
    shown: Option<String>,
    /// When the camera, the open file and Blender's place for the window were last said or
    /// heard (seconds since the start).
    at: Times,
}

#[derive(Default)]
struct Times {
    camera: f32,
    shows: f32,
    dock: f32,
}

impl Link {
    /// Says `topic` to the session's other windows; false with no session.
    pub(crate) fn say(&self, topic: Topic) -> bool {
        self.send(&Request::Say(topic))
    }

    fn send(&self, request: &Request) -> bool {
        let Ok(mut out) = self.out.lock() else { return false };
        let sent = out.as_mut().is_some_and(|sender| sender.send(request).is_ok());
        if !sent {
            *out = None;
        }
        sent
    }
}

/// The session's jobs of this project that go on, for the toolbar's bar; none with no session.
#[derive(Resource, Default)]
pub(crate) struct Jobs {
    heard: Arc<Mutex<Vec<Job>>>,
    gone: Arc<AtomicBool>,
    going: Vec<Job>,
}

impl Jobs {
    pub fn running(&self) -> Option<&Job> {
        self.going.iter().find(|job| job.state == JobState::Running)
    }
}

pub(crate) fn jobs_plugin(app: &mut App) {
    app.init_resource::<Jobs>().add_systems(PreUpdate, |mut jobs: ResMut<Jobs>| {
        if jobs.gone.swap(false, Ordering::Relaxed) {
            jobs.going.clear();
        }
        let heard = jobs.heard.lock().map(|mut heard| std::mem::take(&mut *heard)).unwrap_or_default();
        for job in heard {
            jobs.going.retain(|known| known.id != job.id);
            if !job.over() {
                jobs.going.push(job);
            }
        }
    });
}

pub(crate) fn plugin(app: &mut App, dir: PathBuf) {
    let (send, heard) = channel();
    let out = Arc::new(Mutex::new(None));
    let sender = out.clone();
    let jobs = app.world().resource::<Jobs>();
    let (known, gone) = (jobs.heard.clone(), jobs.gone.clone());
    std::thread::spawn(move || {
        loop {
            if let Some(mut client) = Client::connect("editor", &dir) {
                *sender.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = client.sender().ok();
                while let Some(event) = client.event() {
                    match event {
                        Event::Said { said, .. } => {
                            if send.send(said).is_err() {
                                return;
                            }
                        }
                        Event::Job(job) => known.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(job),
                        _ => {}
                    }
                }
                *sender.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
                // No session, no word of how its jobs end.
                gone.store(true, Ordering::Relaxed);
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    app.add_editor_toggle(LINK, KeyCode::KeyV, true)
        .insert_resource(Link { heard: Mutex::new(heard), out, told: None, pose: None, moved: false, linked: false, shown: None, at: Times::default() })
        .add_systems(Update, (hear, say::shows, say::tell, say::edit, say::layout).chain())
        // After everything that moves the camera this frame.
        .add_systems(PostUpdate, say::look);
}

/// The open file's own entities: below its root and inside no prefab's instance.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Own<'w, 's> {
    pub(crate) opened: Res<'w, Opened>,
    pub(crate) parents: Query<'w, 's, &'static ChildOf>,
    pub(crate) instances: Query<'w, 's, &'static IsA>,
    pub(crate) ids: Query<'w, 's, (Entity, &'static SourceId)>,
}

impl Own<'_, '_> {
    /// The instance `entity` is inside of (not the instance itself).
    pub(crate) fn instance(&self, entity: Entity) -> Option<Entity> {
        let root = self.opened.root?;
        self.parents.iter_ancestors(entity).take_while(|ancestor| *ancestor != root).find(|ancestor| self.instances.contains(*ancestor))
    }

    /// The id of `entity`, else of the nearest entity above it, up to `stop` (not included).
    pub(crate) fn id(&self, entity: Entity, stop: Option<Entity>) -> Option<String> {
        std::iter::once(entity).chain(self.parents.iter_ancestors(entity)).take_while(|at| Some(*at) != stop).find_map(|at| self.ids.get(at).ok().map(|(_, id)| id.0.clone()))
    }

    /// The open file's own entity with one of the ids (the first id found wins).
    fn find(&self, wanted: &[&str]) -> Option<Entity> {
        let root = self.opened.root?;
        let own = |entity: Entity| self.parents.iter_ancestors(entity).any(|ancestor| ancestor == root) && self.instance(entity).is_none();
        wanted.iter().find_map(|id| self.ids.iter().find(|(entity, found)| found.0 == *id && own(*entity)).map(|(entity, _)| entity))
    }
}

#[allow(clippy::too_many_arguments)]
fn hear(time: Res<Time<Real>>, mut link: ResMut<Link>, own: Own, toggles: Res<EditorToggles>, mut dock: ResMut<Dock>, mut cameras: Query<&mut Transform, With<Camera3d>>, mut acts: MessageWriter<Act>) {
    let heard: Vec<Topic> = link.heard.lock().map(|heard| heard.try_iter().collect()).unwrap_or_default();
    for said in heard {
        let file = said.file().map(|file| file.replace('\\', "/"));
        let here = file.is_some() && file == own.opened.path;
        match said {
            Topic::Open { .. } => {
                acts.write(Act::Open(file.unwrap_or_default()));
            }
            Topic::Select { ids, .. } if here => {
                let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
                let found = own.find(&ids);
                link.told = Some(found);
                acts.write(Act::Select(found));
            }
            Topic::Camera { position, rotation, .. } if here && toggles.is_on(LINK) => {
                let pose = Transform::from_translation(Vec3::from(position)).with_rotation(Quat::from_array(rotation).normalize());
                for mut transform in &mut cameras {
                    *transform = pose;
                }
                (link.pose, link.moved) = (Some(pose), false);
            }
            Topic::Dock { hwnd, rect, holes, hidden, .. } if here => {
                let wanted = match rect.filter(|_| hwnd != 0) {
                    Some(rect) => Wanted::Inside(Place { parent: hwnd as isize, rect, holes }),
                    None if hidden => Wanted::Hidden,
                    None => Wanted::Own,
                };
                link.at.dock = time.elapsed_secs();
                if dock.wanted != wanted {
                    dock.wanted = wanted;
                }
            }
            _ => {}
        }
    }
}
