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
use fauri_editor_ui::{Add, Button, Fields, Item, Label, Loc, Spacer, Title, Tone, Wording, key, theme};
use fauri_session::Job;
use fauri_session::create::Kind;
use fauri_session::game::same;

use crate::frame::Part;
use crate::machine::Machine;
use crate::session::Session;
use crate::{Does, Hub, Section};

/// What a project's page is filled from.
pub struct Shown<'a> {
    pub dir: &'a Path,
    pub project: &'a Project,
    pub hub: &'a Hub,
    pub session: &'a Session,
    pub devices: &'a crate::devices::Devices,
    pub machine: &'a Machine,
    pub fields: &'a Fields,
}

impl Shown<'_> {
    /// The project's job that is not over and is the one `wanted`.
    pub fn job(&self, wanted: impl Fn(&Job) -> bool) -> Option<Job> {
        self.session.service.view().jobs.into_iter().find(|job| !job.over() && same(&job.project, self.dir) && wanted(job))
    }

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
            node.add(Title::new(title, line));
        }
        Part::Body => match shown.hub.section {
            Section::Scenes => crate::sources::fill(node, shown, Kind::Scene),
            Section::Prefabs => crate::sources::fill(node, shown, Kind::Prefab),
            Section::Run => crate::run_page::fill(node, shown),
            Section::Setup => crate::setup::fill(node, shown),
            Section::Problems => crate::session::problems(node, shown),
            // Filled by `texts` once the page is built.
            Section::Texts => {}
        },
    }
}

fn head(shown: &Shown) -> (Wording, Wording) {
    match shown.hub.section {
        Section::Scenes => (key("page-scenes"), key("page-scenes-line")),
        Section::Prefabs => (key("page-prefabs"), key("page-prefabs-line")),
        Section::Run => (key("page-run"), key("page-run-line")),
        Section::Setup => (key("page-setup"), Loc::new("page-setup-line").with("version", fauri_session::blenders::wanted().to_string()).into()),
        Section::Texts => (key("page-texts"), key("page-texts-line")),
        Section::Problems => (key("page-problems"), key("page-problems-line")),
    }
}

fn side(node: &mut ChildSpawnerCommands, shown: &Shown) {
    node.add(Button::quiet(key("page-back"), Does::Back));
    node.add(Label::new(shown.project.name.clone()).size(theme::size::NAME).margin(UiRect::top(Val::Px(10.0))));
    node.add(Label::new(shown.dir.file_name().unwrap_or_default().to_string_lossy()).dim().margin(UiRect::bottom(Val::Px(8.0))));
    let problems = shown.session.problems(shown.dir).len();
    let blender_ready = shown.machine.shown.as_ref().is_none_or(|scan| scan.ready);
    // Something goes on in a section: its item turns a spinner, whichever section is open.
    let importing = |kind: Kind| shown.session.service.sources(shown.dir).iter().any(|source| crate::sources::kind_of(source) == kind && shown.job(|job| shown.session.service.game(shown.dir).is_some_and(|game| job.title.ends_with(&game.relative(&source.blend)))).is_some());
    let acting = shown.job(|job| job.title.starts_with("Build ") || shown.project.actions.iter().any(|action| action.name == job.title)).is_some();
    let items = [
        (Section::Scenes, "page-scenes", shown.count(Kind::Scene).to_string(), Tone::Dim, importing(Kind::Scene)),
        (Section::Prefabs, "page-prefabs", shown.count(Kind::Prefab).to_string(), Tone::Dim, importing(Kind::Prefab)),
        (Section::Run, "page-run", String::new(), Tone::Dim, acting),
        (Section::Setup, "page-setup", if blender_ready { String::new() } else { "!".to_owned() }, Tone::Warn, crate::setup::busy(shown)),
        (Section::Texts, "page-texts", String::new(), Tone::Dim, false),
        (Section::Problems, "page-problems", if problems > 0 { problems.to_string() } else { String::new() }, Tone::Bad, false),
    ];
    for (section, name, mark, tone, busy) in items {
        node.add(Item::new(key(name), Does::Go(section)).chosen(shown.hub.section == section).busy(busy).mark(mark, tone));
    }
    node.add(Spacer).add(Label::new(key("page-editor-alone")).dim()).add(Button::main(key("page-open-editor"), Does::Editor));
}
