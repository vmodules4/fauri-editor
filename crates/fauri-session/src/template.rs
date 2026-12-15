//! A new game: a folder with a small game that runs on a PC and on a Quest, its project file
//! and the types Blender's add-on offers. The files are `template/*.in` with `{{names}}` filled.

use std::path::Path;

use crate::game::Game;
use crate::run::run;
use crate::tools;

/// Where the engine is fetched from.
const ENGINE: &str = "https://github.com/vmodules4/fauri.git";

/// (path below the game's folder, text with `{{names}}`).
const FILES: [(&str, &str); 10] = [
    ("Cargo.toml", include_str!("../template/Cargo.toml.in")),
    ("src/lib.rs", include_str!("../template/src/lib.rs.in")),
    ("src/main.rs", include_str!("../template/src/main.rs.in")),
    ("quest/Cargo.toml", include_str!("../template/quest/Cargo.toml.in")),
    ("quest/src/lib.rs", include_str!("../template/quest/src/lib.rs.in")),
    ("quest/AndroidManifest.xml", include_str!("../template/quest/AndroidManifest.xml.in")),
    ("project.ron", include_str!("../template/project.ron.in")),
    ("README.md", include_str!("../template/README.md.in")),
    (".gitignore", include_str!("../template/gitignore.in")),
    (".gitattributes", include_str!("../template/gitattributes.in")),
];

/// What the folder's name gives: `my-game` (the package), `my_game` (in code), `My Game`.
#[derive(Debug, PartialEq, Eq)]
pub struct Names {
    pub package: String,
    pub lib: String,
    pub title: String,
}

impl Names {
    pub fn of(folder: &str) -> Result<Self, String> {
        let package = folder.trim().to_ascii_lowercase().replace([' ', '_'], "-");
        let fine = package.len() <= 40
            && package.starts_with(|c: char| c.is_ascii_lowercase())
            && package.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && !package.ends_with('-')
            && !package.contains("--");
        if !fine {
            return Err(format!("\"{folder}\" cannot name a game: Latin letters, digits and - (a letter first), like my-game"));
        }
        let word = |word: &str| word[..1].to_ascii_uppercase() + &word[1..];
        Ok(Self { lib: package.replace('-', "_"), title: package.split('-').map(word).collect::<Vec<_>>().join(" "), package })
    }

    fn fill(&self, text: &str) -> String {
        let version = fauri_contract::ENGINE_VERSION;
        let major_minor = version.split('.').take(2).collect::<Vec<_>>().join(".");
        text.replace("{{package}}", &self.package)
            .replace("{{lib}}", &self.lib)
            .replace("{{title}}", &self.title)
            .replace("{{engine}}", ENGINE)
            .replace("{{version}}", version)
            .replace("{{engine_version}}", &major_minor)
    }
}

/// Writes the game into `dir` (made when missing; it must hold nothing yet). `title`: the
/// game's name when the folder's is not it.
pub fn write(dir: &Path, title: Option<&str>) -> Result<Game, String> {
    let folder = dir.file_name().map(|name| name.to_string_lossy().into_owned()).ok_or_else(|| format!("{} has no name", dir.display()))?;
    let mut names = Names::of(&folder)?;
    if let Some(title) = title {
        if title.trim().is_empty() || title.contains(['"', '\\', '<', '>', '&', '\n']) {
            return Err(format!("\"{title}\" cannot be the game's name"));
        }
        names.title = title.trim().to_owned();
    }
    let failed = |error: std::io::Error| format!("{}: {error}", dir.display());
    if dir.is_dir() && std::fs::read_dir(dir).map_err(failed)?.next().is_some() {
        return Err(format!("{} is not empty", dir.display()));
    }
    for (path, text) in FILES {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap_or(dir)).map_err(failed)?;
        std::fs::write(&file, names.fill(text)).map_err(failed)?;
    }
    std::fs::create_dir_all(dir.join("assets")).map_err(failed)?;
    Game::open(dir)
}

/// Writes the project's `registry.json` (the component types Blender's add-on offers) with the
/// engine's editor: a new game has no types of its own yet.
pub fn types(game: &Game) -> Result<(), String> {
    let done = run(tools::editor(game)?.args(["--registry", "--background", "--mute"]))?;
    if done.ok { Ok(()) } else { Err(format!("writing the types failed:\n{}", done.tail(6))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_name_gives_the_names() {
        let names = Names::of("Space_Golf 2").unwrap();
        assert_eq!(names, Names { package: "space-golf-2".into(), lib: "space_golf_2".into(), title: "Space Golf 2".into() });
        for bad in ["", "2048", "игра", "a--b", "a-", "a/b", "-a"] {
            assert!(Names::of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_name_in_the_files_is_filled() {
        let names = Names::of("my-game").unwrap();
        for (path, text) in FILES {
            let filled = names.fill(text);
            assert!(!filled.contains("{{") && !filled.contains("}}"), "{path}");
        }
    }

    #[test]
    fn the_game_is_written_once() {
        let dir = std::env::temp_dir().join(format!("fauri-template-{}", std::process::id())).join("my-game");
        let _ = std::fs::remove_dir_all(&dir);
        let game = write(&dir, Some("My Own Game")).unwrap();
        assert_eq!(game.project.name, "My Own Game");
        assert_eq!(game.project.engine.as_deref().map(fauri_contract::engine_fits), Some(true));
        assert_eq!(game.project.android.len(), 1);
        assert!(std::fs::read_to_string(dir.join("quest/Cargo.toml")).unwrap().contains("name = \"my-game-quest\""));
        assert!(write(&dir, None).unwrap_err().contains("not empty"));
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
