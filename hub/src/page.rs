//! A project's page, in sections the sidebar lists - one thing to do in each:
//!
//! * Scenes, Prefabs (`sources`): what is made in Blender; open one, make a new one;
//! * Run (`run_page`): the project's own actions (play, build, send to a headset), the action
//!   after an import, the devices connected;
//! * Setup (`setup`): which Blender is used, the ones the machine has, the engine's programs;
//! * Problems (`session`): what failed and why, until it is fixed.
//!
//! The sidebar also goes back to the projects and opens the editor alone. A section's item
//! says how much is in it, or that it needs a look.

use std::path::Path;

use bevy::prelude::*;
use fauri_editor_api::Project;
use fauri_session::create::Kind;

use crate::frame::Part;
use crate::machine::Machine;
use crate::session::Session;
use crate::ui::{BAD, CHOSEN, DIM, Look, SIDE, TEXT, WARN, button, label, quiet, spacer, spinner};
use crate::{Does, Hub, Section};

/// What a project's page is filled from.
pub struct Shown<'a> {
    pub dir: &'a Path,
    pub project: &'a Project,
    pub hub: &'a Hub,
    pub session: &'a Session,
    pub devices: &'a crate::devices::Devices,
    pub machine: &'a Machine,
}

impl Shown<'_> {
    /// How many of the project's sources become that kind of file.
    fn count(&self, kind: Kind) -> usize {
        self.session.service.sources(self.dir).iter().filter(|source| crate::sources::kind_of(source) == kind).count()
    }
}

pub fn fill(node: &mut ChildSpawnerCommands, part: Part, shown: &Shown) {
    match part {
        Part::Side => side(node, shown),
        Part::Head => {
            let (title, line) = head(shown);
            node.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|text| {
                text.spawn(label(title, 22.0, TEXT));
                text.spawn(label(line, 12.0, DIM));
            });
        }
        Part::Body => match shown.hub.section {
            Section::Scenes => crate::sources::fill(node, shown, Kind::Scene),
            Section::Prefabs => crate::sources::fill(node, shown, Kind::Prefab),
            Section::Run => crate::run_page::fill(node, shown),
            Section::Setup => crate::setup::fill(node, shown),
            Section::Problems => crate::session::problems(node, shown),
        },
    }
}

fn head(shown: &Shown) -> (&'static str, String) {
    match shown.hub.section {
        Section::Scenes => ("Scenes", "Made in Blender. Open shows a scene in Blender and in the editor side by side; saving in Blender updates it.".to_owned()),
        Section::Prefabs => ("Prefabs", "Things scenes are built of, made in Blender: a collection in its own file.".to_owned()),
        Section::Run => ("Run", "Play the game, build it, send it to a headset: what this project can do.".to_owned()),
        Section::Setup => ("Setup", format!("The programs the hub works with. Blender must be {}.", fauri_session::blenders::wanted())),
        Section::Problems => ("Problems", "What failed, for which file, and what the tool said. A problem leaves the list when it is fixed.".to_owned()),
    }
}

fn side(node: &mut ChildSpawnerCommands, shown: &Shown) {
    quiet(node, "< All projects", Does::Back);
    node.spawn((Node { margin: UiRect::top(Val::Px(10.0)), ..default() }, label(shown.project.name.clone(), 18.0, TEXT)));
    node.spawn((Node { margin: UiRect::bottom(Val::Px(8.0)), ..default() }, label(shown.dir.file_name().unwrap_or_default().to_string_lossy().into_owned(), 12.0, DIM)));
    let problems = shown.session.problems(shown.dir).len();
    let blender_ready = shown.machine.shown.as_ref().is_none_or(|scan| scan.ready);
    let items = [
        (Section::Scenes, "Scenes", shown.count(Kind::Scene).to_string(), DIM),
        (Section::Prefabs, "Prefabs", shown.count(Kind::Prefab).to_string(), DIM),
        (Section::Run, "Run", String::new(), DIM),
        (Section::Setup, "Setup", if blender_ready { String::new() } else { "!".to_owned() }, WARN),
        (Section::Problems, "Problems", if problems > 0 { problems.to_string() } else { String::new() }, BAD),
    ];
    // Something goes on in a section: its item turns a spinner, whichever section is open.
    let jobs = shown.session.service.view().jobs;
    let importing = |kind: Kind| shown.session.service.sources(shown.dir).iter().any(|source| crate::sources::kind_of(source) == kind && jobs.iter().any(|job| !job.over() && job.title.ends_with(&shown.session.service.game(shown.dir).map(|game| game.relative(&source.blend)).unwrap_or_default())));
    let acting = jobs.iter().any(|job| !job.over() && fauri_session::game::same(&job.project, shown.dir) && shown.project.actions.iter().any(|action| action.name == job.title));
    let turning = |section: Section| match section {
        Section::Scenes => importing(Kind::Scene),
        Section::Prefabs => importing(Kind::Prefab),
        Section::Run => acting,
        Section::Setup => crate::setup::blender_job(shown).is_some() || shown.machine.shown.as_ref().is_none_or(|scan| scan.searching),
        Section::Problems => false,
    };
    for (section, name, mark, color) in items {
        let chosen = shown.hub.section == section;
        let base = if chosen { CHOSEN } else { SIDE };
        let item = Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)), align_items: AlignItems::Center, border_radius: BorderRadius::all(Val::Px(3.0)), ..default() };
        node.spawn((Button, item, BackgroundColor(base), Look(base), Does::Go(section))).with_children(|item| {
            item.spawn(label(name, 15.0, if chosen { TEXT } else { DIM }));
            spacer(item);
            if turning(section) {
                spinner(item, 13.0, TEXT);
            }
            item.spawn((Node { margin: UiRect::left(Val::Px(8.0)), ..default() }, label(mark, 13.0, color)));
        });
    }
    spacer(node);
    node.spawn(label("The editor alone, with no file open in Blender:", 12.0, DIM));
    button(node, "Open editor", Does::Editor);
}
