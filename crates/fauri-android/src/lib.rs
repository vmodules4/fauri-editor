//! A project's Android builds, as `project.ron` names them (`fauri_editor_api::android`):
//!
//! * [`apk::build`]: the application library for Android, packed, aligned and signed into
//!   the project's `dist/`, installed on the device if asked (`fauri android build`);
//! * [`push::push`]: changed assets to the installed app, without a new APK
//!   (`fauri android push`);
//! * [`res`]: the application's name per language (`app-name` of the game's texts) as
//!   `res/values-<qualifier>/strings.xml`, packed by aapt2;
//! * [`bench::bench`]: the frame cost on a headset (`fauri android bench`).
//!
//! The engine's part (the OpenXR loader the APK carries) comes from the crates the
//! application links: each says where its libraries are (`cargo::metadata`). The build goes
//! to `android/` in the workspace's target folder, so a work folder with one target folder
//! for every workspace builds the engine once.

pub mod apk;
pub mod bench;
pub mod cargo;
pub mod pack;
pub mod push;
pub mod res;
pub mod sdk;

use std::process::{Command, ExitStatus, Stdio};

/// Runs the program with its output shown as it comes.
pub(crate) fn status(command: &mut Command) -> Result<ExitStatus, String> {
    let name = command.get_program().to_string_lossy().into_owned();
    command.stdin(Stdio::null()).status().map_err(|error| format!("cannot start {name}: {error}"))
}

/// Runs the program; its output.
pub(crate) fn output(command: &mut Command) -> Result<String, String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let done = command.stdin(Stdio::null()).output().map_err(|error| format!("cannot start {name}: {error}"))?;
    if !done.status.success() {
        return Err(format!("{name} failed: {}", String::from_utf8_lossy(&done.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

pub(crate) fn check(status: ExitStatus, what: &str) -> Result<(), String> {
    status.success().then_some(()).ok_or_else(|| format!("{what} failed ({status})"))
}
