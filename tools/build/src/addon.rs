//! Blender's Fauri Export add-on (`blender/engine_export`) as the zip Blender installs, and
//! installed into a Blender 5.2+ (`blender --command extension install-file`). Skein is
//! installed the same way by hand, or by the hub.

use std::path::Path;
use std::process::Command;

use crate::pack::{files, zip};

pub fn pack(to: &Path) -> Result<(), String> {
    let folder = crate::root().join("blender/engine_export");
    let sources: Vec<_> = std::fs::read_dir(&folder).map_err(|error| crate::pack::fail(&folder, error))?.flatten().map(|item| item.path()).filter(|file| file.is_file() && file.extension().is_none_or(|extension| extension != "pyc")).collect();
    let mut sources = if sources.is_empty() { files(&folder)? } else { sources };
    sources.sort();
    zip(&folder, &sources, to)
}

pub fn install(blender: &Path, zip: &Path) -> Result<(), String> {
    let done = Command::new(blender).args(["--background", "--command", "extension", "install-file", "-r", "user_default", "--enable"]).arg(zip).status().map_err(|error| crate::pack::fail(blender, error))?;
    done.success().then_some(()).ok_or_else(|| format!("installing into {} failed", blender.display()))
}
