//! The editor's boundary: it depends on the engine and on nothing of a game. Fails when a
//! package of the editor's workspace depends by path on anything outside the editor that is
//! not the engine's (a `fauri-*` package of another workspace: the engine's clone in a work
//! folder). A game checks that the editor does not name it with `fauri check-names`.

use std::path::Path;
use std::process::Command;

#[test]
fn the_editor_depends_on_nothing_of_a_game() {
    let editor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let done = Command::new(env!("CARGO")).args(["metadata", "--format-version", "1", "--no-deps", "--manifest-path"]).arg(editor.join("Cargo.toml")).output().unwrap();
    assert!(done.status.success(), "cargo metadata failed: {}", String::from_utf8_lossy(&done.stderr));
    // --no-deps lists the workspace's members with the dependencies they declare, of all kinds.
    let meta: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
    let mut problems = Vec::new();
    for package in meta["packages"].as_array().unwrap() {
        for dependency in package["dependencies"].as_array().unwrap() {
            let (Some(path), name) = (dependency["path"].as_str(), dependency["name"].as_str().unwrap_or_default()) else { continue };
            let inside = Path::new(path).canonicalize().is_ok_and(|path| path.starts_with(&editor));
            if !inside && !name.starts_with("fauri-") {
                problems.push(format!("{} -> {name} at {path}", package["name"]));
            }
        }
    }
    assert!(problems.is_empty(), "the editor depends on what is not the engine's:\n{}", problems.join("\n"));
}
