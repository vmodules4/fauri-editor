//! The editor as a client of the project's session (`eng_session::bus`, served by the hub or
//! `eng serve`): it hears what the hub and Blender say to the project's windows and does it.
//! With no session the editor works alone and looks for one again every few seconds.
//!
//! * `open` (`file`: an asset path): show that scene or prefab - the hub's page opens a file in
//!   Blender and here at once.
//!
//! An unattended editor (`--background`, `--registry`) does not connect - nothing must change
//! what it shows - unless `--session` asks for it.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use bevy::prelude::*;
use eng_session::Event;
use eng_session::bus::Client;
use serde_json::Value;

use crate::Act;

/// What the session's other clients said: topic and data.
#[derive(Resource)]
struct Heard(Mutex<Receiver<(String, Value)>>);

pub(crate) fn plugin(app: &mut App, dir: PathBuf) {
    let (send, heard) = channel();
    std::thread::spawn(move || {
        loop {
            if let Some(mut client) = Client::connect("editor", &dir) {
                while let Some(event) = client.event() {
                    if let Event::Said { topic, data, .. } = event
                        && send.send((topic, data)).is_err()
                    {
                        return;
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    app.insert_resource(Heard(Mutex::new(heard))).add_systems(Update, hear);
}

fn hear(heard: Res<Heard>, mut acts: MessageWriter<Act>) {
    let Ok(heard) = heard.0.lock() else { return };
    while let Ok((topic, data)) = heard.try_recv() {
        if let ("open", Some(file)) = (topic.as_str(), data.get("file").and_then(Value::as_str)) {
            acts.write(Act::Open(file.replace('\\', "/")));
        }
    }
}
