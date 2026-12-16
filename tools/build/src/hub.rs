//! The hub's folder: the hub with the editor as executables, with what the hub's session runs
//! beside them - the `fauri` command (Blender's add-on finds it here too), the converter
//! (`asset-import`), the engine's Blender scripts (`blender/`) and the add-on packed
//! (`engine_export.zip`) - and the licences (`LICENSE.txt`, `THIRD-PARTY.txt`: the packages it
//! is built from). No Cargo is needed to run it, and nothing in it is of a game.
//!
//! `--together` builds the four programs in one Cargo run: what they share is compiled once (a
//! clean machine, CI). Without it each is built alone, as the editor's own Rebuild (F5) does,
//! so the two share what is built.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::pack::fail;

/// (package, the executable it builds)
const PROGRAMS: [(&str, &str); 4] = [("fauri-hub", "fauri-hub"), ("fauri-editor-app", "fauri-editor"), ("fauri-asset-import", "asset-import"), ("fauri-cli", "fauri")];
const EXE: &str = std::env::consts::EXE_SUFFIX;

fn metadata(root: &Path, all: bool) -> Result<serde_json::Value, String> {
    let mut cargo = Command::new("cargo");
    cargo.args(["metadata", "--format-version", "1", "--manifest-path"]).arg(root.join("Cargo.toml"));
    if !all {
        cargo.arg("--no-deps");
    }
    let done = cargo.output().map_err(|error| format!("cannot start cargo: {error}"))?;
    if !done.status.success() {
        return Err(format!("cargo metadata failed:\n{}", String::from_utf8_lossy(&done.stderr)));
    }
    serde_json::from_slice(&done.stdout).map_err(|error| error.to_string())
}

fn cargo_build(root: &Path, target: &Path, debug: bool, packages: &[&str]) -> Result<(), String> {
    let mut cargo = Command::new("cargo");
    cargo.arg("build").arg("--manifest-path").arg(root.join("Cargo.toml")).arg("--target-dir").arg(target);
    if !debug {
        // An editor is built often: no whole-program pass. The same settings as the editor's
        // own Rebuild (F5), so the two share what is built.
        cargo.arg("--release").env("CARGO_PROFILE_RELEASE_LTO", "off").env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "16");
    }
    for package in packages {
        cargo.args(["-p", package]);
    }
    let done = cargo.status().map_err(|error| format!("cannot start cargo: {error}"))?;
    done.success().then_some(()).ok_or_else(|| format!("building {} failed", packages.join(", ")))
}

/// Copies a built program into the folder. One that is running there cannot be written over,
/// but it can be renamed: it is moved aside (`<name>.old.exe`, removed by a later build) and
/// keeps running until it is closed.
fn place(from: &Path, to: &Path) -> Result<(), String> {
    let aside = |number: usize| to.with_extension(format!("old{}{EXE}", if number == 0 { String::new() } else { number.to_string() }));
    let free = (0..8).map(aside).filter(|file| std::fs::remove_file(file).is_ok() || !file.exists()).next();
    if std::fs::copy(from, to).is_ok() {
        return Ok(());
    }
    let free = free.ok_or_else(|| format!("{} is running, and so are the ones moved aside before", to.display()))?;
    std::fs::rename(to, &free).and_then(|()| std::fs::copy(from, to)).map_err(|error| fail(to, error))?;
    println!("{} is running: the new one starts with its next launch", to.file_name().unwrap_or_default().to_string_lossy());
    Ok(())
}

fn copy_scripts(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|error| fail(to, error))?;
    for item in std::fs::read_dir(from).map_err(|error| fail(from, error))?.flatten() {
        if item.path().extension().is_some_and(|extension| extension == "py") {
            std::fs::copy(item.path(), to.join(item.file_name())).map_err(|error| fail(&item.path(), error))?;
        }
    }
    Ok(())
}

/// The packages the hub is built from (whatever Cargo resolves, for any system), as lines.
fn third_party(root: &Path) -> Result<String, String> {
    let all = metadata(root, true)?;
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    let mut lines: Vec<String> = all["packages"].as_array().into_iter().flatten().filter(|package| !package["source"].is_null()).map(|package| format!("{} {}  {}  {}", text(&package["name"]), text(&package["version"]), text(&package["license"]), text(&package["repository"]))).collect();
    lines.sort();
    Ok(format!("Fauri Hub is built from these packages (name, version, licence, source):\n\n{}\n", lines.join("\n")))
}

pub fn build(out: &Path, debug: bool, together: bool) -> Result<(), String> {
    let root = crate::root();
    // The workspace's target folder (a work folder's .cargo/config.toml may name a shared one).
    let target = PathBuf::from(metadata(&root, false)?["target_directory"].as_str().ok_or("cargo metadata names no target folder")?);
    std::fs::create_dir_all(out).map_err(|error| fail(out, error))?;
    let packages: Vec<&str> = PROGRAMS.iter().map(|(package, _)| *package).collect();
    if together {
        cargo_build(&root, &target, debug, &packages)?;
    }
    for (package, program) in PROGRAMS {
        if !together {
            cargo_build(&root, &target, debug, &[package])?;
        }
        let file = format!("{program}{EXE}");
        place(&target.join(if debug { "debug" } else { "release" }).join(&file), &out.join(&file))?;
    }
    // The scripts the session runs Blender with (export_glb.py and the add-on's modules).
    let scripts = out.join("blender");
    let _ = std::fs::remove_dir_all(&scripts);
    copy_scripts(&root.join("blender"), &scripts)?;
    copy_scripts(&root.join("blender/engine_export"), &scripts.join("engine_export"))?;
    crate::addon::pack(&out.join("engine_export.zip"))?;
    std::fs::copy(root.join("LICENSE"), out.join("LICENSE.txt")).map_err(|error| fail(&root.join("LICENSE"), error))?;
    std::fs::write(out.join("THIRD-PARTY.txt"), third_party(&root)?).map_err(|error| fail(out, error))?;
    for (_, program) in PROGRAMS {
        let file = out.join(format!("{program}{EXE}"));
        println!("{:<28} {:>6} MB", file.file_name().unwrap_or_default().to_string_lossy(), std::fs::metadata(&file).map_or(0, |meta| meta.len()) / (1024 * 1024));
    }
    println!("HUB  {}", out.join(format!("fauri-hub{EXE}")).display());
    Ok(())
}
