//! A project's build for a PC (`project.ron`, `desktop`): what `fauri desktop` and the hub's Run
//! page build for the machine they run on.
//!
//! ```ron
//! desktop: Some((
//!     // The package of the project's Cargo workspace with the game's executable.
//!     package: "my-game",
//!     // Its workspace, when that is not the project folder's.
//!     workspace: Some("app/Cargo.toml"),
//!     // The executable's and the folder's name; the project's name without spaces when none.
//!     name: Some("MyGame"),
//!     // Files and folders of the project copied beside the executable.
//!     include: ["licenses"],
//! )),
//! ```

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DesktopBuild {
    pub package: String,
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub include: Vec<String>,
}

impl DesktopBuild {
    /// The executable's name: `name`, else the project's name with only its letters and digits.
    pub fn title(&self, project: &str) -> String {
        self.name.clone().unwrap_or_else(|| project.chars().filter(|c| c.is_alphanumeric()).collect())
    }
}

/// The system a build made here is for, as its folder is named: `windows-x64`, `macos-arm64`.
pub fn system() -> String {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("{}-{arch}", std::env::consts::OS)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_name_is_the_projects_without_spaces() {
        let build = super::DesktopBuild { package: "g".into(), workspace: None, name: None, include: Vec::new() };
        assert_eq!(build.title("Async Coop"), "AsyncCoop");
        assert_eq!(super::DesktopBuild { name: Some("Duel".into()), ..build }.title("M3 Duel"), "Duel");
    }
}
