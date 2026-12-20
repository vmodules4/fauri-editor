//! What the buttons and the keyboard do. What is started for them is in `start`, what comes
//! back from it in `news`.

use std::path::Path;

use bevy::prelude::*;
use bevy::window::{Monitor, PrimaryMonitor};
use fauri_editor_ui::{Fields, Pressed, Typed};
use fauri_session::create::Kind;
use fauri_session::launch;

use crate::machine::Machine;
use crate::session::Session;
use crate::sources::NAME;
use crate::start::{ask, editor, source, view};
use crate::{Does, Hub, Page, Pick, Section, projects};

pub fn refresh(hub: &mut Hub) {
    hub.entries = projects::all(hub.root.as_deref(), &hub.added);
    hub.dirty = true;
}

#[allow(clippy::too_many_arguments)]
pub fn press(mut pressed: MessageReader<Pressed<Does>>, mut hub: ResMut<Hub>, mut fields: ResMut<Fields>, mut machine: ResMut<Machine>, session: Res<Session>, monitors: Query<&Monitor, With<PrimaryMonitor>>) {
    for Pressed(does) in pressed.read() {
        let project = match hub.page {
            Page::Project(index) => hub.entries.get(index).map(|entry| (index, entry.dir.clone())),
            Page::Projects => None,
        };
        match (*does, project) {
            (Does::Open(index), _) => {
                let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { continue };
                // Its sources are watched from now on, whatever is opened.
                match session.service.open(&dir) {
                    Ok(()) => (hub.page, hub.section, hub.status) = (Page::Project(index), Section::default(), format!("{}: its sources are watched and imported when they change", dir.display())),
                    Err(error) => hub.status = error,
                }
                fields.clear(NAME);
                hub.dirty = true;
            }
            (Does::Back, _) => (hub.page, hub.dirty, hub.status) = (Page::Projects, true, projects::count(&hub.entries, hub.root.as_deref())),
            (Does::Go(section), _) => (hub.section, hub.dirty) = (section, true),
            (Does::View(at), Some((index, dir))) => {
                if let Some(found) = session.service.sources(&dir).get(at).cloned() {
                    view(&mut hub, &session, index, &found.target);
                }
            }
            (Does::Use(at), Some((_, dir))) => {
                let Some(blender) = machine.shown.as_ref().and_then(|scan| scan.found.get(at)).map(|found| found.exe.clone()) else { continue };
                hub.status = match session.service.choose(&dir, &blender) {
                    Ok(_) => format!("setting up {}...", blender.display()),
                    Err(error) => error,
                };
            }
            (Does::Pick, Some(_)) => ask(&mut hub, Pick::Blender),
            (Does::Find, Some(_)) => {
                machine.find();
                hub.status = "searching the disks for Blender...".to_owned();
            }
            (Does::Editor, Some((index, _))) => editor(&mut hub, index, None, None, false),
            (Does::Source(at), Some((index, dir))) => {
                if let Some(found) = session.service.sources(&dir).get(at).cloned() {
                    source(&mut hub, &session, &monitors, index, &found.blend, &found.target);
                }
            }
            (Does::New(kind), Some((_, dir))) => create(&mut hub, &mut fields, &session, &dir, kind),
            (Does::Install, Some((_, dir))) => {
                hub.status = match session.service.install(&dir) {
                    Ok(_) => "installing Blender...".to_owned(),
                    Err(error) => error,
                };
            }
            (Does::Run(at), Some((index, dir))) => {
                let Some(action) = hub.entries.get(index).and_then(|entry| entry.project.as_ref().ok()).and_then(|project| project.actions.get(at)).map(|action| action.name.clone()) else { continue };
                // An unattended run must not put a window on the screen.
                hub.status = match session.service.run(&dir, &action, &unattended_args()) {
                    Ok(_) => format!("{action}..."),
                    Err(error) => error,
                };
            }
            (Does::InstallCompiler, Some((_, dir))) => {
                hub.status = match session.service.install_compiler(&dir) {
                    Ok(_) => "installing the compiler...".to_owned(),
                    Err(error) => error,
                };
            }
            (Does::Desktop(run), Some((_, dir))) => {
                hub.status = match session.service.desktop(&dir, run.then(unattended_args)) {
                    Ok(_) => "building the game for this computer...".to_owned(),
                    Err(error) => error,
                };
            }
            (Does::Play | Does::Folder, Some((_, dir))) => {
                let Some(game) = session.service.game(&dir) else { continue };
                hub.status = match *does {
                    Does::Play => fauri_session::desktop::start(&game, &unattended_args()).map(|exe| format!("started {}", exe.display())),
                    _ => fauri_session::desktop::folder(&game).and_then(|folder| launch::folder(&folder).map(|()| folder.display().to_string())),
                }
                .unwrap_or_else(|error| error);
            }
            (Does::Lang, _) => {
                crate::lang::next();
                hub.status = projects::count(&hub.entries, hub.root.as_deref());
                hub.dirty = true;
            }
            (Does::AfterImport, Some((_, dir))) => {
                let on = !session.service.after_import(&dir);
                if let Err(error) = session.service.set_after_import(&dir, on) {
                    hub.status = error;
                }
                hub.dirty = true;
            }
            (Does::Remove(index), _) => {
                let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { continue };
                hub.added.retain(|added| *added != dir);
                projects::save_added(&hub.added);
                refresh(&mut hub);
            }
            (Does::Add, _) => ask(&mut hub, Pick::Project),
            (Does::Refresh, _) => {
                machine.stale();
                refresh(&mut hub);
            }
            _ => {}
        }
    }
}

/// What a game started by the hub gets in an unattended run: no window on the screen, no sound.
/// `FAURI_UNATTENDED_ARGS` says what else (a level, its moves), instead of quitting in a while.
fn unattended_args() -> Vec<String> {
    if !launch::unattended() {
        return Vec::new();
    }
    let more = std::env::var("FAURI_UNATTENDED_ARGS").unwrap_or_else(|_| "--exit-after 20".to_owned());
    ["--background", "--mute"].into_iter().chain(more.split_whitespace()).map(str::to_owned).collect()
}

/// Makes the scene or prefab of the typed name.
fn create(hub: &mut Hub, fields: &mut Fields, session: &Session, dir: &Path, kind: Kind) {
    let name = fields.text(NAME).trim().to_owned();
    match session.service.create(dir, kind, &name) {
        Ok(_) => {
            hub.status = format!("making the {} {name}...", kind.word());
            fields.clear(NAME);
        }
        Err(error) => hub.status = if name.is_empty() { format!("type the new {}'s name first", kind.word()) } else { error },
    }
    hub.dirty = true;
}

/// In the Scenes and the Prefabs sections the keyboard types the new file's name (the page
/// says where it would go); Enter makes it.
pub fn typed(mut typed: MessageReader<Typed>, mut hub: ResMut<Hub>, mut fields: ResMut<Fields>, session: Res<Session>) {
    for typed in typed.read().filter(|typed| typed.field == NAME) {
        hub.dirty = true;
        let (Page::Project(index), kind) = (hub.page, if hub.section == Section::Prefabs { Kind::Prefab } else { Kind::Scene }) else { continue };
        if let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()).filter(|_| typed.entered) {
            create(&mut hub, &mut fields, &session, &dir, kind);
        }
    }
}
