//! What Windows does for the dock: a window made a child of another process's window, placed
//! there, cut around what the other window shows over it, and made a window of its own again.
//! Handles are plain numbers here (`isize`, as the bus carries them).

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetParent(child: isize, parent: isize) -> isize;
    fn GetWindowLongPtrW(window: isize, index: i32) -> isize;
    fn SetWindowLongPtrW(window: isize, index: i32, value: isize) -> isize;
    fn SetWindowPos(window: isize, after: isize, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
    fn GetWindowRect(window: isize, rect: *mut Rect) -> i32;
    fn IsWindow(window: isize) -> i32;
    fn SetFocus(window: isize) -> isize;
    fn GetFocus() -> isize;
    fn GetForegroundWindow() -> isize;
    fn ShowWindow(window: isize, how: i32) -> i32;
    fn SetWindowRgn(window: isize, region: isize, redraw: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateRectRgn(left: i32, top: i32, right: i32, bottom: i32) -> isize;
    fn CombineRgn(into: isize, one: isize, other: isize, mode: i32) -> i32;
    fn DeleteObject(object: isize) -> i32;
}

const GWL_STYLE: i32 = -16;
const WS_CHILD: isize = 0x4000_0000;
const WS_VISIBLE: isize = 0x1000_0000;
const WS_CLIPSIBLINGS: isize = 0x0400_0000;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_SHOWWINDOW: u32 = 0x0040;
const RGN_DIFF: i32 = 4;

/// A window as it was before it went into another: its style and its place on the screen.
#[derive(Clone, Copy)]
pub(super) struct Before {
    style: isize,
    rect: Rect,
}

pub(super) fn alive(window: isize) -> bool {
    // SAFETY: `IsWindow` takes any value and only looks it up.
    window != 0 && unsafe { IsWindow(window) != 0 }
}

/// Quits the program when `window` is gone: a child window dies with the window it is in, and
/// with it the app's own loop stops (nothing to draw to), so a thread of its own looks.
pub(super) fn quit_with(window: isize) {
    std::thread::spawn(move || {
        while alive(window) {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        std::process::exit(0);
    });
}

/// `window` becomes a child of `parent` at `rect` (left, top, width, height in the parent's
/// pixels). How it was before is returned, for [`leave`].
pub(super) fn enter(window: isize, parent: isize, rect: [i32; 4]) -> Before {
    let mut before = Before { style: 0, rect: Rect::default() };
    // SAFETY: both handles are live windows (the caller checked `alive`), `before.rect` is a
    // valid place to write to, and this runs on the thread that owns `window`.
    unsafe {
        before.style = GetWindowLongPtrW(window, GWL_STYLE);
        GetWindowRect(window, &mut before.rect);
        // A child's style first, then the parent (the order Windows asks for).
        SetWindowLongPtrW(window, GWL_STYLE, WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS);
        SetParent(window, parent);
        SetWindowPos(window, 0, rect[0], rect[1], rect[2], rect[3], SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    before
}

/// The child's place in its parent changed.
pub(super) fn place(window: isize, rect: [i32; 4]) {
    // SAFETY: `window` is a live window of this thread.
    unsafe {
        SetWindowPos(window, 0, rect[0], rect[1], rect[2], rect[3], SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// The window shows all of itself (`size`: its width and height) but `holes` (left, top, width,
/// height from its own corner): there the parent shows through.
pub(super) fn cut(window: isize, size: [i32; 2], holes: &[[i32; 4]]) {
    // SAFETY: `window` is a live window of this thread; the regions are made here, the small
    // ones deleted here, and the whole one is handed to Windows, which then owns it.
    unsafe {
        if holes.is_empty() {
            SetWindowRgn(window, 0, 1);
            return;
        }
        let whole = CreateRectRgn(0, 0, size[0], size[1]);
        for [left, top, width, height] in holes {
            let hole = CreateRectRgn(*left, *top, left + width, top + height);
            CombineRgn(whole, whole, hole, RGN_DIFF);
            DeleteObject(hole);
        }
        SetWindowRgn(window, whole, 1);
    }
}

/// The child is a window of its own again, where and as it was.
pub(super) fn leave(window: isize, before: Before) {
    let Rect { left, top, right, bottom } = before.rect;
    // SAFETY: `window` is a live window of this thread.
    unsafe {
        SetWindowRgn(window, 0, 1);
        SetParent(window, 0);
        SetWindowLongPtrW(window, GWL_STYLE, before.style | WS_VISIBLE);
        SetWindowPos(window, 0, left, top, right - left, bottom - top, SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW);
    }
}

/// The window is shown (without taking the keys) or hidden; it stays where it is.
pub(super) fn show(window: isize, on: bool) {
    const SW_HIDE: i32 = 0;
    const SW_SHOWNA: i32 = 8;
    // SAFETY: `window` is a live window of this thread.
    unsafe {
        ShowWindow(window, if on { SW_SHOWNA } else { SW_HIDE });
    }
}

/// The keys go to `window` (one of this thread's, or the parent a child of this thread is in).
pub(super) fn focus(window: isize) {
    // SAFETY: `SetFocus` refuses a window it may not focus; nothing is read or written here.
    unsafe {
        SetFocus(window);
    }
}

pub(super) fn focused() -> isize {
    // SAFETY: no arguments, reads this thread's state.
    unsafe { GetFocus() }
}

/// The window the person works in now.
pub(super) fn front() -> isize {
    // SAFETY: no arguments, reads the desktop's state.
    unsafe { GetForegroundWindow() }
}
