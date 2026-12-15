//! A game project on disk: the folder of its `project.ron`, its assets folder and its import
//! list (`import.ron`).

use std::path::{Path, PathBuf};

use fauri_editor_api::Project;
use fauri_editor_api::project::PROJECT_FILE;

#[derive(Debug, Clone)]
pub struct Game {
    pub dir: PathBuf,
    pub project: Project,
    pub assets: PathBuf,
}

impl Game {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let dir = clean(dir);
        let project = Project::load(&dir)?;
        Ok(Self { assets: project.asset_dir(&dir), project, dir })
    }

    /// When the project is made for another engine than this program's (`engine` in
    /// project.ron), what to say.
    pub fn engine_problem(&self) -> Option<String> {
        let wanted = self.project.engine.as_deref()?;
        (!fauri_contract::engine_fits(wanted)).then(|| format!("{} is made for engine {wanted}, these tools for {}: use the hub of that engine, or move the project to this one", self.project.name, fauri_contract::ENGINE_VERSION))
    }

    /// The project `path` (a file or a folder) belongs to.
    pub fn above(path: &Path) -> Result<Self, String> {
        let start = clean(path);
        let found = start.ancestors().find(|folder| folder.join(PROJECT_FILE).is_file());
        Self::open(found.ok_or_else(|| format!("{} is in no project (no {PROJECT_FILE} above it)", path.display()))?)
    }

    /// The import list.
    pub fn list(&self) -> PathBuf {
        self.dir.join("import.ron")
    }

    /// `path` below the project folder, with forward slashes.
    pub fn relative(&self, path: &Path) -> String {
        let path = clean(path);
        path.strip_prefix(&self.dir).unwrap_or(&path).to_string_lossy().replace('\\', "/")
    }
}

/// The absolute path without Windows' `\\?\` prefix (other programs do not take it).
pub fn clean(path: &Path) -> PathBuf {
    let full = path.canonicalize().or_else(|_| std::path::absolute(path)).unwrap_or_else(|_| path.to_path_buf());
    PathBuf::from(full.to_string_lossy().trim_start_matches(r"\\?\"))
}

/// The same folder or file, however its letters are cased.
pub fn same(one: &Path, other: &Path) -> bool {
    clean(one).to_string_lossy().eq_ignore_ascii_case(&clean(other).to_string_lossy())
}
