//! Where a project's texts are: its folder, its assets and `assets/locales/`.

use std::path::{Path, PathBuf};

use fauri_locale::{MANIFEST_FILE, Manifest};
use serde::Deserialize;

/// The project file of the editor; only its `assets` is read here.
const PROJECT_FILE: &str = "project.ron";
/// The folder of the texts inside the assets folder.
pub const LOCALES: &str = "locales";

/// A project's texts on disk.
#[derive(Clone, Debug)]
pub struct Locales {
    /// The project folder: code is looked for below it, findings name files from it.
    pub root: PathBuf,
    pub assets: PathBuf,
    /// `assets/locales`.
    pub dir: PathBuf,
}

#[derive(Deserialize)]
struct ProjectFile {
    #[serde(default = "assets")]
    assets: String,
}

fn assets() -> String {
    "assets".to_owned()
}

impl Locales {
    /// The texts of the project at `path`: a folder with `project.ron` or below one (its
    /// `assets`), else the folder itself if it is the project, assets or locales folder.
    /// The locales folder need not exist yet (`fauri loc init`).
    pub fn find(path: &Path) -> Result<Self, String> {
        let path = std::path::absolute(path).map_err(|error| format!("{}: {error}", path.display()))?;
        if !path.is_dir() {
            return Err(format!("{} is not a folder", path.display()));
        }
        if let Some(root) = path.ancestors().find(|folder| folder.join(PROJECT_FILE).is_file()) {
            let text = std::fs::read_to_string(root.join(PROJECT_FILE)).map_err(|error| error.to_string())?;
            let project: ProjectFile = ron::from_str(&text).map_err(|error| format!("{}: {error}", root.join(PROJECT_FILE).display()))?;
            return Ok(Self::at(root, &root.join(project.assets)));
        }
        let assets = if path.join(MANIFEST_FILE).is_file() {
            path.parent().unwrap_or(&path).to_path_buf()
        } else if path.join(LOCALES).is_dir() {
            path.clone()
        } else if path.join("assets").is_dir() {
            path.join("assets")
        } else {
            path.clone()
        };
        let root = match path.starts_with(&assets) && assets.parent().is_some() {
            true => assets.parent().unwrap_or(&assets).to_path_buf(),
            false => path.clone(),
        };
        Ok(Self::at(&root, &assets))
    }

    fn at(root: &Path, assets: &Path) -> Self {
        Self { root: root.to_path_buf(), assets: assets.to_path_buf(), dir: assets.join(LOCALES) }
    }

    pub fn manifest_file(&self) -> PathBuf {
        self.dir.join(MANIFEST_FILE)
    }

    /// The text of `locales.ron` and what it says.
    pub fn manifest(&self) -> Result<(String, Manifest), String> {
        let file = self.manifest_file();
        let text = std::fs::read_to_string(&file).map_err(|_| format!("{} not found: start with `fauri loc init`", self.show(&file)))?;
        let manifest = Manifest::parse(&text).map_err(|error| format!("{}: {}", self.show(&file), error.0))?;
        Ok((text, manifest))
    }

    /// Whether the project has texts at all.
    pub fn exists(&self) -> bool {
        self.manifest_file().is_file()
    }

    /// `<lang>/<table>.ftl`.
    pub fn table_file(&self, lang: &str, table: &str) -> PathBuf {
        self.dir.join(lang).join(format!("{table}.ftl"))
    }

    /// `<lang>/.state.ron`.
    pub fn state_file(&self, lang: &str) -> PathBuf {
        self.dir.join(lang).join(crate::state::FILE)
    }

    /// A path as findings show it: from the project folder, with `/`.
    pub fn show(&self, path: &Path) -> String {
        path.strip_prefix(&self.root).unwrap_or(path).to_string_lossy().replace('\\', "/")
    }
}

/// Writes a text file with LF line ends, making its folder.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    std::fs::write(path, text.replace("\r\n", "\n")).map_err(|error| format!("{}: {error}", path.display()))
}
