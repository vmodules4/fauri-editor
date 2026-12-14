//! The Android devices connected (`eng_session::devices`), asked for every few seconds on a
//! thread of its own once a page that shows them is open, so the page says whether the headset
//! is there before a button that needs it is pressed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::prelude::*;
use eng_session::devices;

use crate::{Hub, Page};

/// The last answer: the devices, or why they cannot be listed; none before the first.
type Answer = Option<Result<Vec<devices::Device>, String>>;

#[derive(Resource, Default)]
pub struct Devices {
    found: Arc<Mutex<Answer>>,
    asking: Arc<AtomicBool>,
}

impl Devices {
    /// What the page says of the devices.
    pub fn line(&self) -> String {
        match self.found.lock().ok().and_then(|found| found.clone()) {
            None => "Devices: looking...".to_owned(),
            Some(Err(error)) => format!("Devices: {}", error.lines().next().unwrap_or_default()),
            Some(Ok(list)) if list.is_empty() => "Devices: none (plug the headset in and allow USB debugging in it)".to_owned(),
            Some(Ok(list)) => format!("Devices: {}", list.iter().map(|device| format!("{} {}{}", device.model, device.serial, if device.ready() { String::new() } else { format!(" ({})", device.state) }).trim().to_owned()).collect::<Vec<_>>().join(", ")),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Devices>().add_systems(Update, watch);
}

/// Starts the asking when a project that shows its devices is on the page; a changed answer
/// builds the page again.
fn watch(devices: Res<Devices>, mut hub: ResMut<Hub>, mut shown: Local<String>) {
    let wanted = matches!(hub.page, Page::Project(index) if hub.entries.get(index).and_then(|entry| entry.project.as_ref().ok()).is_some_and(|project| project.devices));
    if !wanted {
        return;
    }
    if !devices.asking.swap(true, Ordering::Relaxed) {
        let found = devices.found.clone();
        std::thread::spawn(move || {
            loop {
                let now = devices::list();
                if let Ok(mut found) = found.lock() {
                    *found = Some(now);
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        });
    }
    let line = devices.line();
    if *shown != line {
        *shown = line;
        hub.dirty = true;
    }
}
