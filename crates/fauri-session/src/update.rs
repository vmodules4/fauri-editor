//! The hub updating itself from its releases. A release has, for each system, a list
//! (`update-<system>.json`) of the pieces the hub's folder is made of - each executable, and
//! the files beside them - with what is in each (`content`, a hash of its files). The hub's
//! folder keeps the list it was made from (`update.json`); a piece is downloaded only when its
//! content differs, checked against the list's SHA-256 and unpacked over the old one. A
//! program that is running is moved aside (`<name>.old`) and the new one starts with its next
//! launch.
//!
//! A hub built from the sources has no `update.json` and is not updated. `FAURI_UPDATE_URL`
//! names another place with the list and the pieces (a folder, a mirror).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::run::run;
use crate::toolchain::{download, sha256, system};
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
    pub fn megabytes(&self) -> u64 {
        self.changed.iter().map(|piece| piece.size).sum::<u64>().div_ceil(1024 * 1024)
    }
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

/// Puts `new` where `old` is; a file in use is moved aside first.
fn put(new: &Path, old: &Path) -> Result<(), String> {
    std::fs::create_dir_all(old.parent().unwrap_or(Path::new("."))).map_err(|error| error.to_string())?;
    if std::fs::rename(new, old).is_ok() {
        return Ok(());
    }
    let aside = PathBuf::from(format!("{}.old", old.display()));
    let _ = std::fs::remove_file(&aside);
    std::fs::rename(old, &aside).and_then(|()| std::fs::rename(new, old)).map_err(|error| format!("{}: {error}", old.display()))
}

/// Downloads the changed pieces and puts them into the hub's folder.
pub fn apply(update: &Update, say: &mut dyn FnMut(String)) -> Result<(), String> {
    let home = home().ok_or("this hub was built from the sources: build it again instead")?;
    let stage = home.join("update");
    for piece in &update.changed {
        say(format!("downloading {} ({} MB)...", piece.name, piece.size.div_ceil(1024 * 1024)));
        let archive = below(&stage, &piece.asset)?;
        download(&place(&piece.asset, &update.list.version), &archive)?;
        if sha256(&archive)? != piece.sha256 {
            let _ = std::fs::remove_file(&archive);
            return Err(format!("{} is not the file the list names: try again", piece.asset));
        }
        let unpacked = stage.join("new");
        std::fs::create_dir_all(&unpacked).map_err(|error| error.to_string())?;
        let mut unpack = if cfg!(target_os = "linux") { Command::new("unzip") } else { Command::new(system("tar")) };
        if cfg!(target_os = "linux") { unpack.args(["-o", "-q"]).arg(&archive).arg("-d").arg(&unpacked) } else { unpack.arg("-xf").arg(&archive).arg("-C").arg(&unpacked) };
        let done = run(&mut unpack)?;
        if !done.ok {
            return Err(format!("unpacking {} failed:\n{}", piece.asset, done.tail(4)));
        }
        let _ = std::fs::remove_file(&archive);
    }
    // Everything is here and checked: only now is the folder changed.
    say("putting the new files in place...".to_owned());
    for file in update.changed.iter().flat_map(|piece| &piece.files) {
        let new = below(&stage.join("new"), file)?;
        executable(&new);
        put(&new, &below(&home, file)?)?;
    }
    for file in &update.gone {
        let _ = std::fs::remove_file(below(&home, file)?);
    }
    let text = serde_json::to_string_pretty(&update.list).map_err(|error| error.to_string())?;
    std::fs::write(home.join(KEPT), text).map_err(|error| error.to_string())?;
    let _ = std::fs::remove_dir_all(&stage);
    Ok(())
}

/// A zip keeps no permissions: the programs are made runnable again.
fn executable(file: &Path) {
    #[cfg(unix)]
    if file.extension().is_none() {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = file;
}

/// Removes what an earlier update moved aside, once it is no longer in use.
pub fn tidy() {
    let Some(home) = home() else { return };
    for item in std::fs::read_dir(home).into_iter().flatten().flatten() {
        if item.path().extension().is_some_and(|extension| extension == "old") {
            let _ = std::fs::remove_file(item.path());
        }
    }
}

/// What the person chose about updates.
pub fn mode() -> Updates {
    Settings::load().updates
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
    fn a_file_outside_the_folder_is_refused() {
        assert!(below(Path::new("hub"), "blender/a.py").is_ok());
        for file in ["../a", "/etc/a", "a/../../b", ""] {
            assert!(below(Path::new("hub"), file).is_err(), "{file}");
        }
    }
}
