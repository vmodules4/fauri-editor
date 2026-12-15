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
//!
//! A crate whose files cannot be in any repository (a vendor's SDK, the product's keys) names a
//! folder of the *project* instead, and what must be in it:
//!
//! ```toml
//! [package.metadata.fauri.android-files]
//! folder = ".vendor"                 # below the project; `env` names a variable that overrides it
//! env = "VENDOR_DIR"
//! needs = ["android/classes.dex", "android/libs/{abi}/libvendor.so", "assets/vendor.env"]
//! ```
//!
//! From that folder an APK takes `android/classes.dex`, `android/libs/<abi>/*.so` and `assets/*`
//! (a build with `online: true`, and only when every file of `needs` is there).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

pub struct Metadata {
    /// The workspace's target folder (`--target-dir` or the `.cargo/config.toml` above it).
    pub target_dir: PathBuf,
    /// The library folders of the crates `package` depends on, itself included.
    pub libs: Vec<PathBuf>,
    /// The project folders those crates take files from.
    pub files: Vec<ProjectFiles>,
}

/// `[package.metadata.fauri.android-files]` of a crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFiles {
    pub folder: String,
    pub env: Option<String>,
    /// Paths below the folder, `{abi}` standing for the ABI.
    pub needs: Vec<String>,
}

impl ProjectFiles {
    fn read(value: &Value) -> Option<Self> {
        let texts = |value: &Value| value.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        Some(Self { folder: value["folder"].as_str()?.to_owned(), env: value["env"].as_str().map(str::to_owned), needs: texts(&value["needs"]) })
    }

    /// The folder on this machine, when everything it needs for `abi` is in it.
    pub fn found(&self, project: &Path, abi: &str) -> Option<PathBuf> {
        let folder = self.env.as_ref().and_then(std::env::var_os).filter(|value| !value.is_empty()).map(PathBuf::from).unwrap_or_else(|| project.join(&self.folder));
        self.needs.iter().all(|file| folder.join(file.replace("{abi}", abi)).is_file()).then_some(folder)
    }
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
    let linked = || packages.iter().filter(|one| one["id"].as_str().is_some_and(|id| seen.contains(id)));
    let files = linked().filter_map(|one| ProjectFiles::read(&one["metadata"]["fauri"]["android-files"])).collect();
    let libs = linked()
        .filter_map(|one| {
            let folder = one["metadata"]["fauri"]["android-libs"].as_str()?;
            Some(Path::new(one["manifest_path"].as_str()?).parent()?.join(folder))
        })
        .collect();
    Ok(Metadata { target_dir, libs, files })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crate_names_the_project_files_it_needs() {
        let value: Value = serde_json::from_str(r#"{"folder": ".vendor", "env": "FAURI_TEST_NO_SUCH_VARIABLE", "needs": ["android/libs/{abi}/libvendor.so", "assets/vendor.env"]}"#).unwrap();
        let files = ProjectFiles::read(&value).unwrap();
        assert_eq!(files.needs.len(), 2);
        assert!(ProjectFiles::read(&Value::Null).is_none());

        let project = std::env::temp_dir().join(format!("fauri-android-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        std::fs::create_dir_all(project.join(".vendor/android/libs/arm64-v8a")).unwrap();
        std::fs::create_dir_all(project.join(".vendor/assets")).unwrap();
        std::fs::write(project.join(".vendor/assets/vendor.env"), "").unwrap();
        assert_eq!(files.found(&project, "arm64-v8a"), None);
        std::fs::write(project.join(".vendor/android/libs/arm64-v8a/libvendor.so"), "").unwrap();
        assert_eq!(files.found(&project, "arm64-v8a"), Some(project.join(".vendor")));
        assert_eq!(files.found(&project, "x86_64"), None);
        std::fs::remove_dir_all(&project).unwrap();
    }
}
