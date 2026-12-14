//! The editor's window inside Blender's (Windows): Blender's add-on keeps one of its areas for
//! the engine's view and says where it is ([`Place`], heard by `session`); the editor makes
//! its own window a child of Blender's there - one window instead of two. Blender's menus and
//! tooltips that fall over the area are cut out of the editor's window, so they show.
//!
//! * Blender's layout without the view (Alt+F7 goes round the layouts): the window is hidden
//!   and draws a few frames a second, until Blender gives it a place again.
//! * Not kept inside Blender (the add-on's switch, another file shown, the session gone): a
//!   window of its own again, where it was.
//! * The keys go where the mouse is, as between Blender's own areas: to the editor while the
//!   cursor is over it (and Blender is the window worked in), back to Blender when it leaves.
//! * Blender closing takes its child windows with it: the editor then quits (`win::quit_with`).
//! * `--dock` (the hub starts the two together): the window stays hidden until it has a place,
//!   or for [`PATIENCE`] - no window jumping across the screen.
//!
//! The window is changed behind Bevy's back (a child's style, its place): nothing here touches
//! the `Window` component while docked, or the window system would take the style back.

#[cfg(windows)]
mod win;

#[cfg(windows)]
use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
#[cfg(windows)]
use bevy::window::RawHandleWrapper;
use bevy::winit::WinitSettings;
#[cfg(windows)]
use {bevy::winit::UpdateMode, std::time::Duration};

/// Seconds a `--dock` window waits hidden for its place in Blender.
const PATIENCE: f32 = 12.0;

/// Where the editor's window belongs inside another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    /// The other window's handle.
    pub parent: isize,
    /// Left, top, width, height in the other window's pixels.
    pub rect: [i32; 4],
    /// What the other window shows over that rectangle (from the rectangle's own corner).
    pub holes: Vec<[i32; 4]>,
}

/// What Blender says of this window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Wanted {
    /// A window of its own.
    #[default]
    Own,
    /// Not shown: Blender's layout without the view.
    Hidden,
    /// Inside Blender's window.
    Inside(Place),
}

#[derive(Resource, Default)]
pub(crate) struct Dock {
    pub wanted: Wanted,
    /// Where it is inside Blender's window, and how it was before it went in.
    #[cfg(windows)]
    now: Option<(Place, win::Before)>,
    /// Hidden at Blender's wish (and drawing slowly meanwhile: the pace to come back to).
    hidden: Option<WinitSettings>,
    /// Seconds a window started hidden still waits for a place.
    waiting: Option<f32>,
    /// The window is watched: gone with Blender's, the editor quits.
    watched: bool,
}

impl Dock {
    /// Shown inside Blender's window.
    pub(crate) fn inside(&self) -> bool {
        #[cfg(windows)]
        return self.now.is_some() && self.hidden.is_none();
        #[cfg(not(windows))]
        false
    }
}

pub(crate) fn plugin(app: &mut App, hidden: bool) {
    app.insert_resource(Dock { waiting: hidden.then_some(PATIENCE), ..default() });
    if hidden {
        let world = app.world_mut();
        let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
        for mut window in windows.iter_mut(world) {
            window.visible = false;
        }
    }
    app.add_systems(Update, wait);
    #[cfg(windows)]
    app.add_systems(Update, (dock, keys).chain().after(wait));
}

/// A window started hidden that got no place shows as a window of its own.
fn wait(time: Res<Time<Real>>, mut dock: ResMut<Dock>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    let Some(left) = dock.waiting else { return };
    if dock.inside() || dock.hidden.is_some() {
        dock.waiting = None;
    } else if left <= 0.0 {
        dock.waiting = None;
        show(&mut windows);
    } else {
        dock.waiting = Some(left - time.delta_secs());
    }
}

fn show(windows: &mut Query<&mut Window, With<PrimaryWindow>>) {
    for mut window in windows {
        if !window.visible {
            window.visible = true;
        }
    }
}

#[cfg(windows)]
fn handle(windows: &Query<&RawHandleWrapper, With<PrimaryWindow>>) -> Option<isize> {
    match windows.single().ok()?.get_window_handle() {
        raw_window_handle::RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// Brings the window to where it is wanted: into Blender's, to another place there, out of
/// sight, or out as a window of its own. On the main thread: the window is this thread's.
#[cfg(windows)]
fn dock(_main: NonSendMarker, mut dock: ResMut<Dock>, mut pace: ResMut<WinitSettings>, handles: Query<&RawHandleWrapper, With<PrimaryWindow>>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    let Some(window) = handle(&handles) else { return };
    let wanted = match dock.wanted.clone() {
        Wanted::Inside(place) if !win::alive(place.parent) || place.rect[2] <= 0 || place.rect[3] <= 0 => Wanted::Own,
        wanted => wanted,
    };
    if wanted == Wanted::Hidden {
        if dock.hidden.is_none() {
            win::show(window, false);
            // Nobody looks: a few frames a second, to hear when to come back.
            let slow = UpdateMode::reactive_low_power(Duration::from_millis(100));
            dock.hidden = Some(std::mem::replace(&mut *pace, WinitSettings { focused_mode: slow, unfocused_mode: slow }));
        }
        return;
    }
    match (dock.now.clone(), wanted) {
        (None, Wanted::Inside(place)) => {
            if !std::mem::replace(&mut dock.watched, true) {
                win::quit_with(window);
            }
            let before = win::enter(window, place.parent, place.rect);
            win::cut(window, [place.rect[2], place.rect[3]], &place.holes);
            info!("docked into Blender's window at {:?}", place.rect);
            dock.now = Some((place, before));
        }
        (Some((now, before)), Wanted::Inside(place)) if now != place => {
            if now.parent != place.parent {
                win::leave(window, before);
                dock.now = None;
                return;
            }
            if now.rect != place.rect {
                win::place(window, place.rect);
            }
            win::cut(window, [place.rect[2], place.rect[3]], &place.holes);
            dock.now = Some((place, before));
        }
        (Some((_, before)), Wanted::Own) => {
            win::leave(window, before);
            dock.now = None;
            info!("a window of its own again");
        }
        _ => {}
    }
    if let Some(usual) = dock.hidden.take() {
        *pace = usual;
        win::show(window, true);
    }
    if dock.now.is_none() && dock.waiting.is_none() {
        // A window of its own is Bevy's again, shown.
        show(&mut windows);
    }
}

/// The keys follow the mouse between the editor and Blender around it.
#[cfg(windows)]
fn keys(_main: NonSendMarker, dock: Res<Dock>, handles: Query<&RawHandleWrapper, With<PrimaryWindow>>, windows: Query<&Window, With<PrimaryWindow>>) {
    let (Some((place, _)), None, Some(window)) = (&dock.now, &dock.hidden, handle(&handles)) else { return };
    let over = windows.single().is_ok_and(|window| window.cursor_position().is_some());
    let mine = win::focused() == window;
    if over && !mine && win::front() == place.parent {
        win::focus(window);
    } else if !over && mine {
        win::focus(place.parent);
    }
}
