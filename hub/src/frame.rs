//! The hub's window: the sidebar on the left (where one is: the projects, or a project's
//! sections), the open page beside it - its head (what it is, and its own buttons) over its
//! body (the cards, scrolled by the wheel) - and the status line along the bottom (what the
//! session is doing now). The projects' page fills them in `home`, a project's in `page`.

use bevy::prelude::*;
use fauri_editor_ui::theme::{SIDE, size};
use fauri_editor_ui::{Add, Fields, Label, ProgressBar, Scrolls, Spacer, Spinner, Tone};

use crate::get::Get;
use crate::machine::Machine;
use crate::session::{NOW, Session};
use crate::{Hub, Page};

/// The nodes a page fills.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Side,
    Head,
    Body,
}

#[derive(Component)]
pub struct Status;

/// The status line's spinner: shown while anything of the hub takes time.
#[derive(Component)]
pub struct Busy;

/// The status line's bar: shown while the job that runs says how far it is.
#[derive(Component)]
pub struct Measure;

pub fn spawn(mut commands: Commands) {
    commands.spawn(Camera2d);
    let column = Node { flex_direction: FlexDirection::Column, ..default() };
    let whole = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..column.clone() };
    commands.spawn(whole).with_children(|whole| {
        whole.spawn(Node { flex_grow: 1.0, min_height: Val::Px(0.0), ..default() }).with_children(|row| {
            row.spawn((Part::Side, BackgroundColor(SIDE), Node { width: Val::Px(214.0), flex_shrink: 0.0, padding: UiRect::all(Val::Px(12.0)), row_gap: Val::Px(4.0), ..column.clone() }));
            row.spawn(Node { flex_grow: 1.0, min_width: Val::Px(0.0), padding: UiRect::axes(Val::Px(20.0), Val::Px(16.0)), row_gap: Val::Px(12.0), ..column.clone() }).with_children(|page| {
                page.spawn((Part::Head, Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }));
                page.spawn((Part::Body, Scrolls, Node { flex_grow: 1.0, min_height: Val::Px(0.0), row_gap: Val::Px(6.0), overflow: Overflow::scroll_y(), ..column.clone() }));
            });
        });
        whole.spawn((BackgroundColor(SIDE), Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), column_gap: Val::Px(8.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() })).with_children(|bar| {
            bar.spawn((Busy, Node { display: Display::None, ..default() })).with_children(|busy| {
                busy.add(Spinner::small(Tone::Plain));
            });
            // The words give way to the bar, not the bar to the words.
            bar.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: Val::Px(0.0), min_width: Val::Px(0.0), overflow: Overflow::clip_x(), ..default() }).with_child((Status, Label::new("").size(size::ROW).dim().one_line().bundle()));
            bar.spawn((Measure, Node { display: Display::None, ..default() })).with_children(|bar| {
                bar.add(ProgressBar::thin(NOW));
            });
        });
    });
}

/// The status line says what the hub says, and turns its spinner while something takes time:
/// a job of the session, a look at the machine, a window that was started and is not there
/// yet.
#[allow(clippy::type_complexity)]
pub fn status(hub: Res<Hub>, session: Res<Session>, machine: Res<Machine>, get: Res<Get>, mut statuses: Query<&mut Text, With<Status>>, mut marks: Query<(&mut Node, Has<Measure>), Or<(With<Busy>, With<Measure>)>>) {
    for mut text in &mut statuses {
        let line = hub.status.lines().next().unwrap_or_default();
        if text.0 != line {
            line.clone_into(&mut text.0);
        }
    }
    let jobs = session.service.view().jobs;
    let working = !hub.waits.is_empty() || get.busy() || (hub.page != Page::Projects && machine.busy()) || jobs.iter().any(|job| !job.over());
    let measured = jobs.iter().any(|job| !job.over() && job.part.is_some());
    for (mut node, measure) in &mut marks {
        let display = if if measure { measured } else { working } { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    mut commands: Commands,
    mut hub: ResMut<Hub>,
    session: Res<Session>,
    devices: Res<crate::devices::Devices>,
    machine: Res<Machine>,
    updates: Res<crate::updates::Updates>,
    get: Res<Get>,
    fields: Res<Fields>,
    mut parts: Query<(Entity, &Part, Option<&mut ScrollPosition>)>,
    mut shown: Local<Option<(Page, crate::Section)>>,
) {
    if !hub.dirty {
        return;
    }
    hub.dirty = false;
    // Another page starts from its top.
    let place = (hub.page, hub.section);
    let moved = shown.replace(place) != Some(place);
    let project = match hub.page {
        Page::Project(index) => hub.entries.get(index).and_then(|entry| Some((entry.dir.clone(), entry.project.as_ref().ok()?.clone()))),
        Page::Projects => None,
    };
    for (entity, part, scrolled) in &mut parts {
        if let Some(mut scrolled) = scrolled.filter(|_| moved) {
            scrolled.0 = Vec2::ZERO;
        }
        let mut node = commands.entity(entity);
        node.despawn_related::<Children>();
        node.with_children(|node| {
            if *part == Part::Body {
                crate::update_view::fill(node, &updates);
            }
            match &project {
                Some((dir, project)) => crate::page::fill(node, *part, &crate::page::Shown { dir, project, hub: &hub, session: &session, devices: &devices, machine: &machine, fields: &fields }),
                None => crate::home::fill(node, *part, &hub, &session, &get),
            }
            if *part == Part::Side {
                // The projects' side is short: its foot goes to the bottom. A project's has its own spacer.
                if project.is_none() {
                    node.add(Spacer);
                }
                crate::update_view::foot(node, &updates);
            }
        });
    }
}
