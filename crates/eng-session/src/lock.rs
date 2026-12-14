//! `import.lock` in the project folder, kept in git: for each source, the fingerprint of the
//! `.blend` (and of the `.blend` files it links, its prefabs) the converted assets were made
//! of. A source whose files no longer give that fingerprint is stale: it is imported again -
//! whether Blender saved it or `git pull` brought it without its assets.
//!
//! One source a line, by name: source, fingerprint, then the linked files, tab separated; paths
//! are below the project folder with forward slashes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::game::Game;
use crate::sources::Source;

pub const FILE: &str = "import.lock";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub fingerprint: String,
    /// The `.blend` files the source links, below the project folder.
    pub links: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lock(pub BTreeMap<String, Entry>);

impl Lock {
    pub fn load(game: &Game) -> Self {
        std::fs::read_to_string(game.dir.join(FILE)).map(|text| Self::parse(&text)).unwrap_or_default()
    }

    pub fn parse(text: &str) -> Self {
        let line = |line: &str| {
            let mut parts = line.split('\t');
            let (source, fingerprint) = (parts.next()?.trim(), parts.next()?.trim());
            (!source.is_empty() && !source.starts_with('#')).then(|| (source.to_owned(), Entry { fingerprint: fingerprint.to_owned(), links: parts.map(str::to_owned).collect() }))
        };
        Self(text.lines().filter_map(line).collect())
    }

    pub fn text(&self) -> String {
        let mut text = String::from("# What the converted assets are made of (eng-session); do not edit.\n");
        for (source, entry) in &self.0 {
            text += &[source.as_str(), entry.fingerprint.as_str()].into_iter().chain(entry.links.iter().map(String::as_str)).collect::<Vec<_>>().join("\t");
            text.push('\n');
        }
        text
    }

    /// Writes the file unless it holds the same.
    pub fn save(&self, game: &Game) -> Result<(), String> {
        let (file, text) = (game.dir.join(FILE), self.text());
        if std::fs::read_to_string(&file).is_ok_and(|old| old.replace("\r\n", "\n") == text) {
            return Ok(());
        }
        std::fs::write(&file, text).map_err(|error| format!("{}: {error}", file.display()))
    }

    /// The source's assets are made of its files as they are now.
    pub fn fresh(&self, game: &Game, source: &Source) -> bool {
        let Some(entry) = self.0.get(&source.source) else { return false };
        let links: Vec<PathBuf> = entry.links.iter().map(|link| game.dir.join(link)).collect();
        fingerprint(&source.blend, &links).is_ok_and(|now| now == entry.fingerprint)
    }

    /// Records that the source was imported from its files as they are now.
    pub fn record(&mut self, game: &Game, source: &Source, links: &[PathBuf]) -> Result<(), String> {
        let mut links: Vec<PathBuf> = links.iter().filter(|link| link.is_file()).cloned().collect();
        links.sort();
        links.dedup();
        let fingerprint = fingerprint(&source.blend, &links)?;
        self.0.insert(source.source.clone(), Entry { fingerprint, links: links.iter().map(|link| game.relative(link)).collect() });
        Ok(())
    }
}

/// FNV-1a over the files' bytes, in order: the same on every machine and Rust version.
pub fn fingerprint(blend: &Path, links: &[PathBuf]) -> Result<String, String> {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for file in std::iter::once(blend).chain(links.iter().map(PathBuf::as_path)) {
        let bytes = std::fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
        for byte in bytes {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        // The files' boundaries count: two files are not their bytes joined.
        hash = (hash ^ 0xff).wrapping_mul(0x0000_0100_0000_01b3);
    }
    Ok(format!("{hash:016x}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_reads_back_and_a_changed_source_is_stale() {
        let dir = std::env::temp_dir().join(format!("eng-session-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("art/export")).unwrap();
        std::fs::write(dir.join("project.ron"), "(name: \"x\")").unwrap();
        std::fs::write(dir.join("art/room.blend"), "room").unwrap();
        std::fs::write(dir.join("art/chair.blend"), "chair").unwrap();
        let game = Game::open(&dir).unwrap();
        let source = Source { source: "art/export/room.glb".into(), target: "scenes/room.bsn".into(), blend: game.dir.join("art/room.blend"), glb: game.dir.join("art/export/room.glb") };
        let mut lock = Lock::default();
        assert!(!lock.fresh(&game, &source));
        lock.record(&game, &source, &[game.dir.join("art/chair.blend"), game.dir.join("art/gone.blend")]).unwrap();
        assert_eq!(lock.0["art/export/room.glb"].links, ["art/chair.blend"]);
        assert_eq!(Lock::parse(&lock.text()), lock);
        assert!(lock.fresh(&game, &source));
        // The prefab it links changed: the scene is stale too.
        std::fs::write(dir.join("art/chair.blend"), "chair 2").unwrap();
        assert!(!lock.fresh(&game, &source));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
