//! A project's page: its scenes and prefabs made in Blender, each with what goes on with it
//! and a button that opens it in Blender and in the project's editor; below them the name of a
//! new one and the buttons that make it; where Blender is, or the button that installs it; and
//! the project's own actions (`project.ron`) as buttons, with the switch of the one run after
//! each import and the devices connected.

use std::path::Path;

use bevy::prelude::*;
use eng_editor_api::Project;
use eng_session::create::Kind;
use eng_session::{JobState, toolchain, tools};

use crate::Does;
use crate::list::{DIM, Part, TEXT, button, card, label};
use crate::session::Session;

pub fn fill(node: &mut ChildSpawnerCommands, part: Part, dir: &Path, project: &Project, name: &str, session: &Session, devices: &crate::devices::Devices) {
    match part {
        Part::Title => {
            button(node, "< Projects", Does::Back);
            node.spawn(label(project.name.clone(), 22.0, TEXT));
            node.spawn(label(dir.display().to_string(), 12.0, DIM));
        }
        Part::List => sources(node, dir, session),
        Part::Tools => {
            for (index, action) in project.actions.iter().enumerate() {
                button(node, &action.name, Does::Run(index));
            }
            if let Some(after) = &project.after_import {
                button(node, &format!("After import: {after} [{}]", if session.service.after_import(dir) { "on" } else { "off" }), Does::AfterImport);
            }
            if project.devices {
                node.spawn(label(devices.line(), 12.0, DIM));
            }
        }
        Part::Bar => {
            button(node, "Editor", Does::Editor);
            node.spawn(label(format!("New: {name}_"), 14.0, TEXT));
            button(node, "Scene", Does::New(Kind::Scene));
            button(node, "Prefab", Does::New(Kind::Prefab));
            node.spawn(label(if name.is_empty() { "type a name, then Scene or Prefab" } else { "" }, 12.0, DIM));
        }
    }
}

fn sources(list: &mut ChildSpawnerCommands, dir: &Path, session: &Session) {
    match tools::blender() {
        Ok(blender) => {
            list.spawn(label(format!("Blender: {}", blender.display()), 12.0, DIM));
        }
        Err(_) => card(list, "Blender is not on this machine".to_owned(), format!("The hub installs Blender {} for itself ({} download); nothing of another Blender is touched.", toolchain::BLENDER_VERSION, toolchain::BLENDER.size), &[("Install Blender", Does::Install)]),
    }
    let view = session.service.view();
    let all = session.service.sources(dir);
    for (index, source) in all.iter().enumerate() {
        let file = source.blend.strip_prefix(dir).unwrap_or(&source.blend).to_string_lossy().replace('\\', "/");
        let busy = view.jobs.iter().find(|job| !job.over() && job.title.ends_with(&file));
        let state = match (busy, view.problems.iter().any(|(_, problem)| problem.key == format!("import:{}", source.source))) {
            (Some(job), _) if job.state == JobState::Running => "   |   importing...",
            (Some(_), _) => "   |   waiting",
            (None, true) => "   |   PROBLEM (see below)",
            (None, false) => "",
        };
        let name = source.blend.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        card(list, name, format!("{file}  ->  {}{state}", source.target), &[("Open", Does::Source(index))]);
    }
    if all.is_empty() {
        list.spawn(label("Nothing made in Blender yet: type a name below and press Scene or Prefab.", 14.0, DIM));
    }
}
