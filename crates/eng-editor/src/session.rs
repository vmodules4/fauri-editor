//! The editor as a client of the project's session (`eng_session::bus`, served by the hub or
//! `eng serve`): it hears what the hub and Blender say to the project's windows, and says what
//! is selected here. With no session the editor works alone and looks for one again every few
//! seconds.
//!
//! * `open` (`file`: an asset path): show that scene or prefab - the hub's page opens a file in
//!   Blender and here at once;
//! * `select` (`file`, `ids`): the object selected in Blender is selected here, and the entity
//!   selected here is said to Blender - by the lasting ids (`eng_scene::SourceId`) of the open
//!   file's own entities (what is inside a prefab's instance stands for the instance);
//! * `camera` (`file`, `position`, `rotation`): Blender's view, followed while the switch
//!   "Follow Blender" is on;
//! * Enter ("Blender" in the toolbar) asks the session to show the selected entity in Blender:
//!   the file it is made in - the prefab's for what is inside an instance - is opened there
//!   and the object selected.
//!
//! An unattended editor (`--background`, `--registry`) does not connect - nothing must change
//! what it shows - unless `--session` asks for it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::prelude::*;
use eng_scene::{IsA, SourceId};
use eng_session::bus::{Client, Sender};
use eng_session::{Event, Request};
use serde_json::{Value, json};

use crate::{Act, EditorToggleApp, EditorToggles, Selected, open::Opened};

pub(crate) const FOLLOW: &str = "Follow Blender";

#[derive(Resource)]
struct Link {
    /// What the session's other clients said: topic and data.
    heard: Mutex<Receiver<(String, Value)>>,
    /// The way to say something, while a session is there.
    out: Arc<Mutex<Option<Sender>>>,
    /// The selection taken from the session: not said back.
    told: Option<Option<Entity>>,
}

impl Link {
    fn send(&self, request: &Request) -> bool {
        let Ok(mut out) = self.out.lock() else { return false };
        let sent = out.as_mut().is_some_and(|sender| sender.send(request).is_ok());
        if !sent {
            *out = None;
        }
        sent
    }
}

pub(crate) fn plugin(app: &mut App, dir: PathBuf) {
    let (send, heard) = channel();
    let out = Arc::new(Mutex::new(None));
    let sender = out.clone();
    std::thread::spawn(move || {
        loop {
            if let Some(mut client) = Client::connect("editor", &dir) {
                *sender.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = client.sender().ok();
                while let Some(event) = client.event() {
                    if let Event::Said { topic, data, .. } = event
                        && send.send((topic, data)).is_err()
                    {
                        return;
                    }
                }
                *sender.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    app.add_editor_toggle(FOLLOW, KeyCode::KeyV, true).insert_resource(Link { heard: Mutex::new(heard), out, told: None }).add_systems(Update, (hear, tell, edit).chain());
}

/// The open file's own entities: below its root and inside no prefab's instance.
#[derive(bevy::ecs::system::SystemParam)]
struct Own<'w, 's> {
    opened: Res<'w, Opened>,
    parents: Query<'w, 's, &'static ChildOf>,
    instances: Query<'w, 's, &'static IsA>,
    ids: Query<'w, 's, (Entity, &'static SourceId)>,
}

impl Own<'_, '_> {
    /// The instance `entity` is inside of (not the instance itself).
    fn instance(&self, entity: Entity) -> Option<Entity> {
        let root = self.opened.root?;
        self.parents.iter_ancestors(entity).take_while(|ancestor| *ancestor != root).find(|ancestor| self.instances.contains(*ancestor))
    }

    /// The id of `entity`, else of the nearest entity above it, up to `stop` (not included).
    fn id(&self, entity: Entity, stop: Option<Entity>) -> Option<String> {
        std::iter::once(entity).chain(self.parents.iter_ancestors(entity)).take_while(|at| Some(*at) != stop).find_map(|at| self.ids.get(at).ok().map(|(_, id)| id.0.clone()))
    }

    /// The open file's own entity with one of the ids (the first id found wins).
    fn find(&self, wanted: &[&str]) -> Option<Entity> {
        let root = self.opened.root?;
        let own = |entity: Entity| self.parents.iter_ancestors(entity).any(|ancestor| ancestor == root) && self.instance(entity).is_none();
        wanted.iter().find_map(|id| self.ids.iter().find(|(entity, found)| found.0 == *id && own(*entity)).map(|(entity, _)| entity))
    }
}

fn numbers<const N: usize>(value: Option<&Value>) -> Option<[f32; N]> {
    let list: Vec<f32> = value?.as_array()?.iter().filter_map(|number| number.as_f64().map(|number| number as f32)).collect();
    list.try_into().ok()
}

fn hear(mut link: ResMut<Link>, own: Own, toggles: Res<EditorToggles>, mut cameras: Query<&mut Transform, With<Camera3d>>, mut acts: MessageWriter<Act>) {
    let heard: Vec<(String, Value)> = link.heard.lock().map(|heard| heard.try_iter().collect()).unwrap_or_default();
    for (topic, data) in heard {
        let file = data.get("file").and_then(Value::as_str).map(|file| file.replace('\\', "/"));
        let here = file.is_some() && file == own.opened.path;
        match (topic.as_str(), file) {
            ("open", Some(file)) => {
                acts.write(Act::Open(file));
            }
            ("select", _) if here => {
                let ids: Vec<&str> = data.get("ids").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
                let found = own.find(&ids);
                link.told = Some(found);
                acts.write(Act::Select(found));
            }
            ("camera", _) if here && toggles.is_on(FOLLOW) => {
                if let (Some(position), Some(rotation)) = (numbers::<3>(data.get("position")), numbers::<4>(data.get("rotation"))) {
                    for mut transform in &mut cameras {
                        *transform = Transform::from_translation(Vec3::from(position)).with_rotation(Quat::from_array(rotation).normalize());
                    }
                }
            }
            _ => {}
        }
    }
}

/// The selection made here is said to the session's other windows.
fn tell(mut link: ResMut<Link>, selected: Res<Selected>, own: Own) {
    if !selected.is_changed() {
        return;
    }
    if link.told.take() == Some(selected.0) {
        return;
    }
    let Some(file) = own.opened.path.clone() else { return };
    let id = selected.0.and_then(|entity| own.id(own.instance(entity).unwrap_or(entity), own.opened.root));
    link.send(&Request::Say { topic: "select".into(), data: json!({ "file": file, "ids": id.into_iter().collect::<Vec<_>>() }) });
}

/// Enter: the selected entity's object in Blender, in the file it is made in.
fn edit(mut acts: MessageReader<Act>, link: Res<Link>, selected: Res<Selected>, own: Own) {
    if !acts.read().any(|act| *act == Act::Edit) {
        return;
    }
    let Some(open) = own.opened.path.clone() else { return };
    let (file, id) = match selected.0 {
        None => (open, None),
        Some(entity) => match own.instance(entity) {
            // Inside an instance: the prefab's file and the object there.
            Some(instance) => (own.instances.get(instance).map(|isa| isa.source.to_string_lossy().replace('\\', "/")).unwrap_or(open), own.id(entity, Some(instance))),
            None => (open, own.id(entity, own.opened.root)),
        },
    };
    if link.send(&Request::Edit { file: file.clone(), ids: id.into_iter().collect() }) {
        info!("Blender: {file}");
    } else {
        warn!("Blender: no session to ask (open the project from the hub)");
    }
}
