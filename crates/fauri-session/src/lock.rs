//! `import.lock` in the project folder, kept in git: for each source, the fingerprint of the
//! `.blend` (and of the `.blend` files it links, its prefabs) the converted assets were made
//! of. A source whose files no longer give that fingerprint is stale: it is imported again -
//! whether Blender saved it or `git pull` brought it without its assets.
//!
//! It also holds the files each source makes below the assets folder: a file no source makes any
//! more is deleted when its source is imported again, and a source may not make another's file
//! differently (the converter refuses: two meshes, materials or images of one name).
//!
//! One source a line, by name: source, fingerprint, then the linked files, tab separated; paths
//! are below the project folder with forward slashes. Then the files it makes, a line each,
//! starting with a tab, below the assets folder.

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
    /// The files it makes, below the assets folder, sorted.
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lock(pub BTreeMap<String, Entry>);

impl Lock {
    pub fn load(game: &Game) -> Self {
        std::fs::read_to_string(game.dir.join(FILE)).map(|text| Self::parse(&text)).unwrap_or_default()
    }

    pub fn parse(text: &str) -> Self {
        let mut lock = Self::default();
        let mut last: Option<String> = None;
        for line in text.lines().map(|line| line.trim_end_matches('\r')) {
            if let Some(file) = line.strip_prefix('\t') {
                if let Some(entry) = last.as_ref().and_then(|source| lock.0.get_mut(source)) {
                    entry.outputs.push(file.trim().to_owned());
                }
                continue;
            }
            let mut parts = line.split('\t');
            let (Some(source), Some(fingerprint)) = (parts.next().map(str::trim), parts.next().map(str::trim)) else { continue };
            if source.is_empty() || source.starts_with('#') {
                continue;
            }
            lock.0.insert(source.to_owned(), Entry { fingerprint: fingerprint.to_owned(), links: parts.map(str::to_owned).collect(), outputs: Vec::new() });
            last = Some(source.to_owned());
        }
        lock
    }

    pub fn text(&self) -> String {
        let mut text = String::from("# What the converted assets are made of, and the files each source makes (fauri-session); do not edit.\n");
        for (source, entry) in &self.0 {
            text += &[source.as_str(), entry.fingerprint.as_str()].into_iter().chain(entry.links.iter().map(String::as_str)).collect::<Vec<_>>().join("\t");
            text.push('\n');
            for file in &entry.outputs {
                text += &format!("\t{file}\n");
            }
        }
        text
    }

    /// Drops the sources that are no longer among `current` (their `.blend` was deleted or moved
    /// out of the list); the files only they made, to delete.
    pub fn forget(&mut self, current: &[Source]) -> Vec<String> {
        let gone: Vec<String> = self.0.keys().filter(|name| !current.iter().any(|source| &source.source == *name)).cloned().collect();
        let mut files: Vec<String> = gone.iter().filter_map(|name| self.0.remove(name)).flat_map(|entry| entry.outputs).collect();
        let kept: std::collections::BTreeSet<&String> = self.0.values().flat_map(|entry| &entry.outputs).collect();
        files.retain(|file| !kept.contains(file));
        files.sort();
        files.dedup();
        files
    }

    /// The files the other sources make, each with one source that makes it.
    pub fn others(&self, source: &str) -> BTreeMap<String, String> {
        self.0.iter().filter(|(other, _)| *other != source).flat_map(|(other, entry)| entry.outputs.iter().map(move |file| (file.clone(), other.clone()))).collect()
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

    /// Records that the source was imported from its files as they are now, making `outputs`;
    /// the files it made before and makes no more (and no other source makes), to delete.
    pub fn record(&mut self, game: &Game, source: &Source, links: &[PathBuf], outputs: Vec<String>) -> Result<Vec<String>, String> {
        let mut links: Vec<PathBuf> = links.iter().filter(|link| link.is_file()).cloned().collect();
        links.sort();
        links.dedup();
        let mut outputs = outputs;
        outputs.sort();
        outputs.dedup();
        let fingerprint = fingerprint(&source.blend, &links)?;
        let others = self.others(&source.source);
        let before = self.0.get(&source.source).map(|entry| entry.outputs.clone()).unwrap_or_default();
        let gone = before.into_iter().filter(|file| outputs.binary_search(file).is_err() && !others.contains_key(file)).collect();
        self.0.insert(source.source.clone(), Entry { fingerprint, links: links.iter().map(|link| game.relative(link)).collect(), outputs });
        Ok(gone)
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
        let dir = std::env::temp_dir().join(format!("fauri-session-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("art/export")).unwrap();
        std::fs::write(dir.join("project.ron"), "(name: \"x\")").unwrap();
        std::fs::write(dir.join("art/room.blend"), "room").unwrap();
        std::fs::write(dir.join("art/chair.blend"), "chair").unwrap();
        let game = Game::open(&dir).unwrap();
        let source = Source { source: "art/export/room.glb".into(), target: "scenes/room.bsn".into(), blend: game.dir.join("art/room.blend"), glb: game.dir.join("art/export/room.glb") };
        let mut lock = Lock::default();
        assert!(!lock.fresh(&game, &source));
        let made = |files: &[&str]| files.iter().map(|file| (*file).to_owned()).collect::<Vec<_>>();
        let gone = lock.record(&game, &source, &[game.dir.join("art/chair.blend"), game.dir.join("art/gone.blend")], made(&["scenes/room.bsn", "materials/wood.bsn", "textures/oak.png"])).unwrap();
        assert!(gone.is_empty());
        assert_eq!(lock.0["art/export/room.glb"].links, ["art/chair.blend"]);
        assert_eq!(lock.0["art/export/room.glb"].outputs, ["materials/wood.bsn", "scenes/room.bsn", "textures/oak.png"]);
        assert_eq!(Lock::parse(&lock.text()), lock);
        assert!(lock.fresh(&game, &source));
        // The prefab it links changed: the scene is stale too.
        std::fs::write(dir.join("art/chair.blend"), "chair 2").unwrap();
        assert!(!lock.fresh(&game, &source));
        // Another source makes the texture too; the room no longer makes the wood or the texture:
        // the wood goes, the texture stays the other's.
        let hall = Source { source: "art/export/hall.glb".into(), target: "scenes/hall.bsn".into(), blend: game.dir.join("art/room.blend"), glb: game.dir.join("art/export/hall.glb") };
        lock.record(&game, &hall, &[], made(&["scenes/hall.bsn", "textures/oak.png"])).unwrap();
        assert_eq!(lock.others("art/export/room.glb")["textures/oak.png"], "art/export/hall.glb");
        assert_eq!(lock.record(&game, &source, &[], made(&["scenes/room.bsn"])).unwrap(), ["materials/wood.bsn"]);
        // The hall's .blend is gone: its own files go, the room keeps its own.
        lock.record(&game, &source, &[], made(&["scenes/room.bsn", "textures/oak.png"])).unwrap();
        assert_eq!(lock.forget(std::slice::from_ref(&source)), ["scenes/hall.bsn"]);
        assert!(!lock.0.contains_key("art/export/hall.glb"));
        // A lock of before the files were listed reads, with none.
        assert!(Lock::parse("# x\nart/export/a.glb\t0123\n").0["art/export/a.glb"].outputs.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
