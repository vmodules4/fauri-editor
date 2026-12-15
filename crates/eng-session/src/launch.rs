//! Starting the programs a person works in, as windows of their own that outlive the job:
//! Blender on a `.blend` (prepared first: its add-ons are this build's).
//!
//! `ENG_UNATTENDED` (testing while somebody works at the machine): the windows started go far
//! off the screen and take no focus - the editor's by the hub (`--background --mute`),
//! Blender's by the add-on (Blender itself keeps a window on the screen wherever it is put).

use std::path::Path;
use std::process::{Command, Stdio};

use crate::{toolchain, tools};

/// A window's place on the screen, in pixels from the left and the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The windows started must not show (`ENG_UNATTENDED`).
pub fn unattended() -> bool {
    std::env::var_os("ENG_UNATTENDED").is_some()
}

/// Opens `blend` in Blender; `at`: where its window goes (`screen_height`: Blender counts
/// from the bottom of the screen).
pub fn blender(blend: &Path, at: Option<(Rect, u32)>) -> Result<(), String> {
    let blender = tools::blender()?;
    toolchain::prepare(&blender, &mut |_| {})?;
    let mut command = Command::new(&blender);
    if unattended() {
        command.arg("--no-window-focus").arg("--window-geometry").args(["-20000", "-20000", "1280", "720"]);
    } else if let Some((rect, screen_height)) = at {
        let bottom = screen_height as i32 - rect.y - rect.height as i32;
        command.arg("--window-geometry").args([rect.x, bottom, rect.width as i32, rect.height as i32].map(|n| n.to_string()));
    }
    // The add-on calls this `eng` (not one it finds above the game).
    if let Ok(eng) = tools::eng() {
        command.env("ENG_CLI", eng);
    }
    command.arg(blend).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(|_| ()).map_err(|error| format!("cannot start {}: {error}", blender.display()))
}
