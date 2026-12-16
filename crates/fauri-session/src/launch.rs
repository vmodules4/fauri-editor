//! Starting the programs a person works in, as windows of their own that outlive the job:
//! Blender on a `.blend` (prepared first: its add-ons are this build's).
//!
//! `FAURI_UNATTENDED` (testing while somebody works at the machine): the windows started go far
//! off the screen and take no focus - the editor's by the hub (`--background --mute`),
//! Blender's by the add-on (Blender itself keeps a window on the screen wherever it is put).

use std::path::Path;
use std::process::Stdio;

use crate::{toolchain, tools};

/// A window's place on the screen, in pixels from the left and the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The windows started must not show (`FAURI_UNATTENDED`).
pub fn unattended() -> bool {
    std::env::var_os("FAURI_UNATTENDED").is_some()
}

/// Opens `blend` in Blender; `at`: where its window goes (`screen_height`: Blender counts
/// from the bottom of the screen).
pub fn blender(blend: &Path, at: Option<(Rect, u32)>) -> Result<(), String> {
    let blender = tools::blender()?;
    toolchain::prepare(&blender, &mut |_| {})?;
    let mut command = tools::blender_command(&blender);
    if unattended() {
        command.arg("--no-window-focus").arg("--window-geometry").args(["-20000", "-20000", "1280", "720"]);
    } else if let Some((rect, screen_height)) = at {
        let bottom = screen_height as i32 - rect.y - rect.height as i32;
        command.arg("--window-geometry").args([rect.x, bottom, rect.width as i32, rect.height as i32].map(|n| n.to_string()));
    }
    command.arg(blend).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(|_| ()).map_err(|error| format!("cannot start {}: {error}", blender.display()))
}

/// Shows `folder` in the system's file manager.
pub fn folder(folder: &Path) -> Result<(), String> {
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(program).arg(folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|error| format!("cannot start {program}: {error}"))
}
