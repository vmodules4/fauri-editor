//! The editor's panels, Unity-like: the toolbar on top (`toolbar`), the Hierarchy over the
//! Project panel on the left (`hierarchy`, `project`), the Inspector on the right
//! (`inspector`); the 3D view shows between them. Lists are rows of buttons, built again only
//! when what they show changes ([`fill`]). What they are made of, and how it looks, is the hub's
//! too (`fauri_editor_ui`).
//!
//! Inside Blender's window (`crate::dock`) the view has an area's width, and Blender its own
//! outliner: the side panels are hidden there, the toolbar stays (wrapping to more lines),
//! and Tab shows the side panels.

mod hierarchy;
mod inspect;
mod inspector;
mod project;
mod toolbar;

use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use fauri_editor_ui::theme::{self, BACKGROUND, SIDE, column, size};
use fauri_editor_ui::{Add, Button, Heard, Item, Kit, Label, Pressed, ProgressBar, Scrolls, Tone};

use crate::dock::Dock;
use crate::{Act, Native};

pub(crate) const LEFT: f32 = 280.0;
pub(crate) const RIGHT: f32 = 360.0;
pub(crate) const TOP: f32 = 30.0;
/// A list row's height: the Hierarchy scrolls to a row by its index.
pub(crate) const ROW: f32 = 19.0;
/// The panels are shown (Tab hides them; never with the native renderer, which does not draw
/// them). Inside Blender's window: the side panels are shown, the toolbar always is.
#[derive(Resource)]
pub(crate) struct PanelShown(pub bool);

/// The cursor is over the 3D view (not over a shown panel).
#[derive(Resource, Default)]
pub(crate) struct OverView(pub bool);

#[derive(Component)]
struct Panels;

/// The panels beside the 3D view, below the toolbar.
#[derive(Component)]
struct Sides;

/// A panel that takes the cursor from the 3D view.
#[derive(Component)]
struct Blocks;

/// The containers the panels fill.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Slot {
    Hierarchy,
    Files,
    Inspector,
    Views,
    Switches,
    /// The language texts are shown in (`crate::texts`).
    Langs,
    Status,
    /// The bar of what goes on: a rebuild, an import.
    Going,
}

/// A row: its text, indent, what a click does, whether it is the selected one, and a fold mark
/// before it (`Some(open)`, a click on it does the second act).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub text: String,
    pub indent: f32,
    pub act: Act,
    pub selected: bool,
    pub fold: Option<(bool, Act)>,
    pub tone: Tone,
}

impl Row {
    pub fn new(text: impl Into<String>, act: Act) -> Self {
        Self { text: text.into(), indent: 0.0, act, selected: false, fold: None, tone: Tone::Plain }
    }
}

pub(crate) fn plugin(app: &mut App, title: &str) {
    let native = app.world().resource::<Native>().0;
    let title = title.to_owned();
    app.insert_resource(PanelShown(!native))
        .init_resource::<OverView>()
        .add_systems(Startup, move |commands: Commands| spawn(commands, &title))
        .add_systems(PreUpdate, over_view.after(bevy::ui::UiSystems::Focus))
        .add_plugins(Kit::<Act>::default())
        .add_systems(Update, (show, press.after(Heard)));
    project::plugin(app);
    hierarchy::plugin(app);
    inspector::plugin(app);
    toolbar::plugin(app);
}

/// A titled section that fills its share of a column, its list in `slot`.
fn section(parent: &mut ChildSpawnerCommands, title: &str, slot: Slot) {
    parent.spawn(Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), min_height: Val::Px(0.0), ..column(0.0) }).with_children(|section| {
        section.spawn((Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), ..default() }, BackgroundColor(SIDE))).with_child(Label::new(title).size(size::ROW).bundle());
        section.spawn((slot, Scrolls, Node { flex_grow: 1.0, min_height: Val::Px(0.0), overflow: Overflow::scroll_y(), padding: UiRect::all(Val::Px(4.0)), ..column(0.0) }));
    });
}

fn spawn(mut commands: Commands, title: &str) {
    let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..column(0.0) };
    commands.spawn((Panels, full)).with_children(|root| {
        // A narrow window (an area of Blender's) wraps the bar to more lines.
        let bar = Node { min_height: Val::Px(TOP), flex_shrink: 0.0, flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, column_gap: Val::Px(10.0), padding: UiRect::horizontal(Val::Px(8.0)), overflow: Overflow::clip(), ..default() };
        root.spawn((Blocks, RelativeCursorPosition::default(), bar, BackgroundColor(SIDE))).with_children(|bar| {
            bar.add(Label::new(title).size(size::ROW).tone(Tone::Accent).one_line());
            for slot in [Slot::Views, Slot::Switches, Slot::Langs] {
                bar.spawn((slot, Node { column_gap: Val::Px(2.0), flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, ..default() }));
            }
            bar.spawn((Slot::Status, Label::new("").dim().bundle(), Node { flex_grow: 1.0, ..default() }));
            bar.spawn((Slot::Going, Node { display: Display::None, ..theme::row() })).with_children(|going| {
                going.add(ProgressBar::thin(toolbar::GOING));
            });
        });
        root.spawn((Sides, Node { flex_grow: 1.0, min_height: Val::Px(0.0), ..default() })).with_children(|body| {
            body.spawn((Blocks, RelativeCursorPosition::default(), Node { width: Val::Px(LEFT), ..column(1.0) }, BackgroundColor(BACKGROUND))).with_children(|left| {
                section(left, &fauri_editor_ui::tr("editor-hierarchy"), Slot::Hierarchy);
                section(left, &fauri_editor_ui::tr("editor-project"), Slot::Files);
            });
            body.spawn(Node { flex_grow: 1.0, ..default() });
            body.spawn((Blocks, RelativeCursorPosition::default(), Node { width: Val::Px(RIGHT), ..column(0.0) }, BackgroundColor(BACKGROUND))).with_children(|right| {
                section(right, &fauri_editor_ui::tr("editor-inspector"), Slot::Inspector);
            });
        });
    });
}

fn show(mut shown: ResMut<PanelShown>, dock: Res<Dock>, native: Res<Native>, mut inside: Local<bool>, mut panels: Query<&mut Visibility, (With<Panels>, Without<Sides>)>, mut sides: Query<&mut Visibility, With<Sides>>) {
    if *inside != dock.inside() {
        // Into Blender's window: the side panels hide; out of it: they are back.
        *inside = dock.inside();
        shown.0 = !*inside && !native.0;
    }
    if !shown.is_changed() {
        return;
    }
    let (all, beside) = if *inside { (!native.0, shown.0) } else { (shown.0, true) };
    let visible = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for mut visibility in &mut panels {
        *visibility = visible(all);
    }
    for mut visibility in &mut sides {
        *visibility = visible(beside);
    }
}

fn over_view(blocks: Query<(&RelativeCursorPosition, &InheritedVisibility), With<Blocks>>, mut over: ResMut<OverView>) {
    let view = !blocks.iter().any(|(cursor, shown)| shown.get() && cursor.cursor_over());
    if over.0 != view {
        over.0 = view;
    }
}

/// Fills `slot` with `rows` (horizontal for the toolbar's slots); `false` if there is no such
/// container yet.
pub(crate) fn fill(commands: &mut Commands, slots: &Query<(Entity, &Slot)>, slot: Slot, rows: &[Row]) -> bool {
    let Some((entity, _)) = slots.iter().find(|(_, other)| **other == slot) else { return false };
    let tall = matches!(slot, Slot::Hierarchy | Slot::Files);
    commands.entity(entity).despawn_related::<Children>().with_children(|parent| {
        for row in rows {
            let height = if tall { Val::Px(ROW) } else { Val::Auto };
            let line = Node { height, flex_shrink: 0.0, align_items: AlignItems::Center, padding: UiRect::left(Val::Px(row.indent)), ..default() };
            parent.spawn(line).with_children(|line| {
                if !tall {
                    line.add(Button::bar(row.text.clone(), row.act.clone()).tone(row.tone));
                    return;
                }
                // The fold mark's place is kept where there is none: the names stay in line.
                line.spawn(Node { width: Val::Px(16.0), flex_shrink: 0.0, justify_content: JustifyContent::Center, ..default() }).with_children(|mark| {
                    mark.add(row.fold.as_ref().map(|(open, act)| Item::dense(if *open { "-" } else { "+" }, act.clone()).tone(Tone::Dim)));
                });
                line.add(Item::dense(row.text.clone(), row.act.clone()).chosen(row.selected).tone(row.tone));
            });
        }
    });
    true
}

fn press(mut pressed: MessageReader<Pressed<Act>>, mut acts: MessageWriter<Act>) {
    acts.write_batch(pressed.read().map(|pressed| pressed.0.clone()));
}
