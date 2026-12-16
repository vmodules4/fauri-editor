//! A game project as the editor and the hub see it: a folder with a `project.ron`.
//!
//! ```ron
//! (
//!     name: "My Game",
//!     // The assets folder, relative to the project folder.
//!     assets: "assets",
//!     // Its folders the Project panel lists.
//!     folders: ["scenes", "prefabs", "materials", "shaders"],
//!     // The package of the project's Cargo workspace that knows the game's types: the engine's
//!     // editor with the game's code linked in (it calls `fauri_editor::run`). Run with
//!     // `--registry` it writes `registry.json`; whoever changes the game's code runs it, the
//!     // hub never does. Every project opens in the one engine's editor, which shows the
//!     // game's components as the files spell them.
//!     types: Some("my-game-editor"),
//!     // Places to look from that the scenes carry (the editor's views 1-9): the entities with
//!     // that component; `{}` in the label is the component's value, `eye` the eyes' place on
//!     // the entity.
//!     viewpoints: [(component: "my_game::Seat", label: "{} seat", eye: (0.0, 1.35, 0.0))],
//!     // The scene's depth for materials that read it (exact ground fog); off when it costs the
//!     // frame too much. The game passes the same to `fauri_graphics_core::SceneLightPlugin`.
//!     scene_depth: true,
//!     // What the hub's page offers to do with the project, as buttons (`fauri run <name>`): a
//!     // program run in the project folder. `detached`: it is a window of its own (the game)
//!     // and runs beside the session's other jobs, which otherwise go one at a time.
//!     actions: [
//!         (name: "Play", program: "cargo", args: ["run", "-p", "my-game", "--"], detached: true),
//!         (name: "Push to Quest", program: "pwsh", args: ["-NoProfile", "-File", "push-quest.ps1"]),
//!     ],
//!     // The action run after each import while the hub's switch for it is on.
//!     after_import: Some("Push to Quest"),
//!     // The page shows the Android devices connected (adb).
//!     devices: true,
//!     // The engine's version the project is made for (major.minor): the hub and `fauri` say
//!     // when theirs differs.
//!     engine: Some("0.1"),
//!     // The Android builds (`fauri android`, see `android.rs`).
//!     android: [],
//!     // The build for a PC (`fauri desktop`, the hub's Run page; see `desktop.rs`).
//!     desktop: Some((package: "my-game")),
//!     // Words that name the game: `fauri check-names` fails when the engine's or the editor's
//!     // crates have one, except on lines with one of `names_except`.
//!     names: ["my-game", "my_game"],
//! )
//! ```

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::android::AndroidBuild;
use crate::desktop::DesktopBuild;

/// The project file's name in a project folder.
pub const PROJECT_FILE: &str = "project.ron";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Project {
    pub name: String,
    #[serde(default = "default_assets")]
    pub assets: String,
    #[serde(default = "default_folders")]
    pub folders: Vec<String>,
    /// The package that writes the project's types (`registry.json`).
    #[serde(default)]
    pub types: Option<String>,
    #[serde(default)]
    pub viewpoints: Vec<ViewRule>,
    #[serde(default = "default_scene_depth")]
    pub scene_depth: bool,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub after_import: Option<String>,
    #[serde(default)]
    pub devices: bool,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub android: Vec<AndroidBuild>,
    #[serde(default)]
    pub desktop: Option<DesktopBuild>,
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub names_except: Vec<String>,
}

/// The entities with a component are places to look from.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ViewRule {
    /// The component's type path, as the scene files name it.
    pub component: String,
    /// `{}` stands for the component's value (`Role::Deaf` gives `Deaf`).
    #[serde(default = "default_label")]
    pub label: String,
    /// The eyes' place on the entity.
    #[serde(default)]
    pub eye: [f32; 3],
}

impl ViewRule {
    /// The label of an entity whose component has this first field (as the file spells it).
    pub fn label_of(&self, value: &str) -> String {
        let word = value.trim_matches('"').rsplit("::").next().unwrap_or_default();
        self.label.replace("{}", word).trim().to_owned()
    }
}

fn default_label() -> String {
    "{}".into()
}

/// Something the hub's page offers to do with the project: a program run in its folder.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Action {
    pub name: String,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// A window of its own: runs beside the session's queue of jobs.
    #[serde(default)]
    pub detached: bool,
}

fn default_scene_depth() -> bool {
    true
}

fn default_assets() -> String {
    "assets".into()
}

fn default_folders() -> Vec<String> {
    vec!["scenes".into(), "prefabs".into(), "materials".into()]
}

impl Project {
    /// Reads `dir/project.ron`.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let file = dir.join(PROJECT_FILE);
        let text = std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        Self::parse(&text).map_err(|error| format!("{}: {error}", file.display()))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|error| error.to_string())
    }

    /// The assets folder of the project in `dir`.
    pub fn asset_dir(&self, dir: &Path) -> PathBuf {
        dir.join(&self.assets)
    }
}

/// The Cargo workspace a project folder belongs to: the nearest folder at or above it with a
/// `Cargo.toml` that has a `[workspace]` section.
pub fn workspace_of(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|folder| std::fs::read_to_string(folder.join("Cargo.toml")).is_ok_and(|text| text.lines().any(|line| line.trim() == "[workspace]")))
        .map(Path::to_path_buf)
}

/// Every project folder at most `depth` folders below `root` (not in `target`, `vendor` or
/// hidden folders), by path.
pub fn discover(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(root, depth, &mut found);
    found.sort();
    found
}

fn walk(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if dir.join(PROJECT_FILE).is_file() {
        found.push(dir.to_path_buf());
    }
    if depth == 0 {
        return;
    }
    let Ok(items) = std::fs::read_dir(dir) else { return };
    for item in items.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if item.path().is_dir() && !name.starts_with('.') && !matches!(name.as_str(), "target" | "vendor" | "node_modules") {
            walk(&item.path(), depth - 1, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_file_reads_with_defaults() {
        let project = Project::parse(r#"(name: "Game", types: Some("game-editor"), viewpoints: [(component: "game::Seat", label: "{} seat", eye: (0.0, 1.5, 0.0)), (component: "game::Focus")], actions: [(name: "Play", program: "cargo", args: ["run"], detached: true), (name: "Pack", program: "pack")], after_import: Some("Pack"))"#).unwrap();
        let views = vec![ViewRule { component: "game::Seat".into(), label: "{} seat".into(), eye: [0.0, 1.5, 0.0] }, ViewRule { component: "game::Focus".into(), label: "{}".into(), eye: [0.0; 3] }];
        let actions = vec![Action { name: "Play".into(), program: "cargo".into(), args: vec!["run".into()], detached: true }, Action { name: "Pack".into(), program: "pack".into(), args: Vec::new(), detached: false }];
        assert_eq!(project, Project { name: "Game".into(), assets: "assets".into(), folders: vec!["scenes".into(), "prefabs".into(), "materials".into()], types: Some("game-editor".into()), viewpoints: views.clone(), scene_depth: true, actions, after_import: Some("Pack".into()), devices: false, engine: None, android: Vec::new(), desktop: None, names: Vec::new(), names_except: Vec::new() });
        assert_eq!((views[0].label_of("Role::Deaf"), views[1].label_of("")), ("Deaf seat".to_owned(), String::new()));
        assert!(Project::parse(r#"(name: "Game")"#).unwrap().actions.is_empty());
        assert!(Project::parse("(assets: \"x\")").is_err());
    }

    #[test]
    fn projects_and_their_workspace_are_found() {
        let root = std::env::temp_dir().join(format!("fauri-editor-projects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["games/a", "games/b/inner", "target/c", "games/a/deep/deeper/d"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join(PROJECT_FILE), "(name: \"x\")").unwrap();
        }
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
        assert_eq!(discover(&root, 3), [root.join("games/a"), root.join("games/b/inner")]);
        assert_eq!(workspace_of(&root.join("games/a")), Some(root.clone()));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
