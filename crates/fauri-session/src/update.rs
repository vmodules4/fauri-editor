//! The hub updating itself from its releases. A release has, for each system, a list
//! (`update-<system>.json`) of the pieces the hub's folder is made of - each executable, and
//! the files beside them - with what is in each (`content`, a hash of its files). The hub's
//! folder keeps the list it was made from (`update.json`); a piece is downloaded only when its
//! content differs, checked against the list's SHA-256 and unpacked over the old one. A
//! program that is running is moved aside (`<name>.old.exe`) and the new one starts with its
//! next launch: the hub starts itself again, an open editor does when it sees its program
//! replaced.
//!
//! A hub built from the sources has no `update.json` and is not updated. `FAURI_UPDATE_URL`
//! names another place with the list and the pieces (a folder, a mirror).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::toolchain::{download, download_with, sha256};
use crate::tools::{Settings, Updates, beside};

const RELEASES: &str = "https://github.com/vmodules4/fauri-editor/releases";
/// The list kept in the hub's folder.
const KEPT: &str = "update.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub name: String,
    /// The piece's archive in the release.
    pub asset: String,
    pub sha256: String,
    pub size: u64,
    /// A hash of what is in it: the same in two releases when nothing in it changed.
    pub content: String,
    /// Its files, relative to the hub's folder.
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub version: String,
    pub pieces: Vec<Piece>,
}

/// A newer hub: its list, and the pieces to download for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub list: List,
    pub changed: Vec<Piece>,
    /// Files of the hub's folder the new version has no more.
    pub gone: Vec<String>,
}

impl Update {
    /// What is to be downloaded, in bytes.
    pub fn bytes(&self) -> u64 {
        self.changed.iter().map(|piece| piece.size).sum()
    }

    pub fn megabytes(&self) -> u64 {
        self.bytes().div_ceil(1024 * 1024)
    }
}

/// How far an update is.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// That piece is being downloaded: the bytes there of all there are to download.
    Downloading { piece: String, done: u64, of: u64 },
    /// Everything is downloaded and checked: the files are being put in place.
    Placing,
}

/// The hub's folder, when it is a released hub's.
pub fn home() -> Option<PathBuf> {
    beside().filter(|folder| folder.join(KEPT).is_file())
}

/// The version of this hub; none for one built from the sources.
pub fn installed() -> Option<List> {
    serde_json::from_str(&std::fs::read_to_string(home()?.join(KEPT)).ok()?).ok()
}

fn place(file: &str, version: &str) -> String {
    match std::env::var("FAURI_UPDATE_URL") {
        Ok(base) => format!("{}/{file}", base.trim_end_matches('/')),
        Err(_) if version.is_empty() => format!("{RELEASES}/latest/download/{file}"),
        Err(_) => format!("{RELEASES}/download/{version}/{file}"),
    }
}

/// What differs between the list a hub was made from and a newer one.
pub fn differ(now: &List, new: List) -> Option<Update> {
    if now.version == new.version {
        return None;
    }
    let same = |piece: &Piece| now.pieces.iter().any(|old| old.name == piece.name && old.content == piece.content);
    let changed: Vec<Piece> = new.pieces.iter().filter(|piece| !same(piece)).cloned().collect();
    let kept = |file: &String| new.pieces.iter().any(|piece| piece.files.contains(file));
    let gone = now.pieces.iter().flat_map(|piece| &piece.files).filter(|file| !kept(file)).cloned().collect();
    Some(Update { list: new, changed, gone })
}

/// Looks for a newer hub; none when this is the newest, or a hub built from the sources.
pub fn check() -> Result<Option<Update>, String> {
    let (Some(home), Some(now)) = (home(), installed()) else { return Ok(None) };
    let file = home.join("update").join("latest.json");
    download(&place(&format!("update-{}.json", fauri_editor_api::desktop::system()), ""), &file)?;
    let text = std::fs::read_to_string(&file).map_err(|error| error.to_string())?;
    let new: List = serde_json::from_str(&text).map_err(|error| format!("the list of the newest version cannot be read: {error}"))?;
    Ok(differ(&now, new))
}

/// A file's path below `folder`, refused when it would leave it.
fn below(folder: &Path, file: &str) -> Result<PathBuf, String> {
    let inside = !file.is_empty() && Path::new(file).components().all(|part| matches!(part, std::path::Component::Normal(_)));
    inside.then(|| folder.join(file)).ok_or_else(|| format!("the update names a file outside the hub's folder: {file}"))
}

/// `<name>.old.exe`, `<name>.old1.exe`, ...: where a program in use is moved to (the editor's
/// own Rebuild names them so too).
fn aside(file: &Path, number: usize) -> PathBuf {
    let number = if number == 0 { String::new() } else { number.to_string() };
    let extension = file.extension().map_or_else(String::new, |extension| format!(".{}", extension.to_string_lossy()));
    file.with_extension(format!("old{number}{extension}"))
}

/// Puts `new` where `old` is; a file in use is moved aside first.
fn put(new: &Path, old: &Path) -> Result<(), String> {
    std::fs::create_dir_all(old.parent().unwrap_or(Path::new("."))).map_err(|error| error.to_string())?;
    if std::fs::rename(new, old).is_ok() {
        return Ok(());
    }
    // The first name no running program holds.
    let free = (0..8).map(|number| aside(old, number)).find(|file| std::fs::remove_file(file).is_ok() || !file.exists()).ok_or_else(|| format!("{} is in use, and so is every older one", old.display()))?;
    std::fs::rename(old, &free).and_then(|()| std::fs::rename(new, old)).map_err(|error| format!("{}: {error}", old.display()))
}

/// Unpacks a piece's archive into `to`; a name that would leave the folder is refused.
fn unpack(archive: &Path, to: &Path) -> Result<(), String> {
    let fail = |error: &dyn std::fmt::Display| format!("{}: {error}", archive.display());
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive).map_err(|error| fail(&error))?).map_err(|error| fail(&error))?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|error| fail(&error))?;
        let name = entry.enclosed_name().ok_or_else(|| fail(&"a file's name leaves the folder"))?;
        let file = to.join(name);
        if entry.is_dir() {
            continue;
        }
        std::fs::create_dir_all(file.parent().unwrap_or(to)).map_err(|error| fail(&error))?;
        std::io::copy(&mut entry, &mut std::fs::File::create(&file).map_err(|error| fail(&error))?).map_err(|error| fail(&error))?;
        // The programs are marked runnable in the archive.
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode));
        }
    }
    Ok(())
}

/// Downloads the changed pieces and puts them into the hub's folder, saying how far it is.
pub fn apply(update: &Update, say: &mut dyn FnMut(Step)) -> Result<(), String> {
    let home = home().ok_or("this hub was built from the sources: build it again instead")?;
    let stage = home.join("update");
    let unpacked = stage.join("new");
    let _ = std::fs::remove_dir_all(&unpacked);
    let (mut before, of) = (0, update.bytes());
    for piece in &update.changed {
        let archive = below(&stage, &piece.asset)?;
        download_with(&place(&piece.asset, &update.list.version), &archive, &mut |bytes| say(Step::Downloading { piece: piece.name.clone(), done: (before + bytes.min(piece.size)).min(of), of }))?;
        before += piece.size;
        say(Step::Downloading { piece: piece.name.clone(), done: before, of });
        if sha256(&archive)? != piece.sha256 {
            let _ = std::fs::remove_file(&archive);
            return Err(format!("{} is not the file the list names: try again", piece.asset));
        }
        unpack(&archive, &unpacked)?;
        let _ = std::fs::remove_file(&archive);
    }
    // Everything is here and checked: only now is the folder changed.
    say(Step::Placing);
    for file in update.changed.iter().flat_map(|piece| &piece.files) {
        put(&below(&unpacked, file)?, &below(&home, file)?)?;
    }
    for file in &update.gone {
        let _ = std::fs::remove_file(below(&home, file)?);
    }
    let text = serde_json::to_string_pretty(&update.list).map_err(|error| error.to_string())?;
    std::fs::write(home.join(KEPT), text).map_err(|error| error.to_string())?;
    let _ = std::fs::remove_dir_all(&stage);
    Ok(())
}

/// Removes what an earlier update moved aside, once it is no longer in use.
pub fn tidy() {
    let Some(home) = home() else { return };
    for item in std::fs::read_dir(home).into_iter().flatten().flatten() {
        let moved = item.path().file_stem().and_then(|stem| Path::new(stem).extension().map(|mark| mark.to_string_lossy().starts_with("old"))).unwrap_or(false) || item.path().extension().is_some_and(|mark| mark.to_string_lossy().starts_with("old"));
        if moved {
            let _ = std::fs::remove_file(item.path());
        }
    }
}

/// What the person chose about updates.
pub fn mode() -> Updates {
    Settings::load().updates
}

/// The page of a version's release, for the person to read what is new.
pub fn notes(version: &str) -> String {
    format!("{RELEASES}/tag/{version}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(name: &str, content: &str, files: &[&str]) -> Piece {
        Piece { name: name.into(), asset: format!("{name}.zip"), sha256: String::new(), size: 3 * 1024 * 1024, content: content.into(), files: files.iter().map(|file| (*file).to_owned()).collect() }
    }

    #[test]
    fn only_the_pieces_that_changed_are_taken() {
        let now = List { version: "v1".into(), pieces: vec![piece("hub", "a", &["fauri-hub.exe"]), piece("files", "b", &["blender/a.py", "blender/old.py"])] };
        assert_eq!(differ(&now, now.clone()), None);
        let new = List { version: "v2".into(), pieces: vec![piece("hub", "a", &["fauri-hub.exe"]), piece("files", "c", &["blender/a.py"]), piece("fauri", "d", &["fauri.exe"])] };
        let update = differ(&now, new).unwrap();
        assert_eq!(update.changed.iter().map(|piece| piece.name.as_str()).collect::<Vec<_>>(), ["files", "fauri"]);
        assert_eq!((update.gone.clone(), update.megabytes()), (vec!["blender/old.py".to_owned()], 6));
    }

    #[test]
    fn a_program_in_use_is_moved_aside_by_name() {
        assert_eq!(aside(Path::new("hub/fauri.exe"), 0), Path::new("hub/fauri.old.exe"));
        assert_eq!(aside(Path::new("hub/fauri.exe"), 2), Path::new("hub/fauri.old2.exe"));
        assert_eq!(aside(Path::new("hub/fauri"), 0), Path::new("hub/fauri.old"));
    }

    #[test]
    fn a_file_outside_the_folder_is_refused() {
        assert!(below(Path::new("hub"), "blender/a.py").is_ok());
        for file in ["../a", "/etc/a", "a/../../b", ""] {
            assert!(below(Path::new("hub"), file).is_err(), "{file}");
        }
    }
}
