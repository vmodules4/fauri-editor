//! What Cargo says about a build's workspace (`cargo metadata`): where it builds, and the
//! native libraries the crates the application links bring for the APK.
//!
//! A crate that needs a prebuilt library beside the application's (the OpenXR loader) says
//! where they are in its manifest, one folder per ABI under it:
//!
//! ```toml
//! [package.metadata.fauri]
//! android-libs = "android/libs"   # android/libs/arm64-v8a/libopenxr_loader.so
//! ```

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

pub struct Metadata {
    /// The workspace's target folder (`--target-dir` or the `.cargo/config.toml` above it).
    pub target_dir: PathBuf,
    /// The library folders of the crates `package` depends on, itself included.
    pub libs: Vec<PathBuf>,
}

pub fn metadata(workspace: &Path, package: &str) -> Result<Metadata, String> {
    let done = Command::new("cargo").args(["metadata", "--format-version", "1", "--manifest-path"]).arg(workspace).output().map_err(|error| format!("cannot start cargo: {error}"))?;
    if !done.status.success() {
        return Err(format!("cargo metadata failed:\n{}", String::from_utf8_lossy(&done.stderr)));
    }
    let json: Value = serde_json::from_slice(&done.stdout).map_err(|error| error.to_string())?;
    let target_dir = PathBuf::from(json["target_directory"].as_str().ok_or("cargo metadata names no target folder")?);
    let packages = json["packages"].as_array().cloned().unwrap_or_default();
    let root = packages.iter().find(|one| one["name"] == package && json["workspace_members"].as_array().is_some_and(|members| members.contains(&one["id"]))).ok_or_else(|| format!("{} has no package {package}", workspace.display()))?;
    let deps: HashMap<&str, Vec<&str>> = json["resolve"]["nodes"].as_array().into_iter().flatten().map(|node| (node["id"].as_str().unwrap_or_default(), node["dependencies"].as_array().into_iter().flatten().filter_map(Value::as_str).collect())).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut queue = vec![root["id"].as_str().unwrap_or_default()];
    while let Some(id) = queue.pop() {
        if seen.insert(id) {
            queue.extend(deps.get(id).into_iter().flatten().copied());
        }
    }
    let libs = packages
        .iter()
        .filter(|one| one["id"].as_str().is_some_and(|id| seen.contains(id)))
        .filter_map(|one| {
            let folder = one["metadata"]["fauri"]["android-libs"].as_str()?;
            Some(Path::new(one["manifest_path"].as_str()?).parent()?.join(folder))
        })
        .collect();
    Ok(Metadata { target_dir, libs })
}
