//! The Blenders already on this machine, so a person who has one is not made to download
//! another: the hub lists them with their versions, the person picks one that is new enough
//! ([`MIN`]) and only the add-ons are put into it (`toolchain::prepare`).
//!
//! Looked for at once ([`find`]): the hub's own (`toolchain`), the one chosen before, the
//! installer's folders (`Blender Foundation` under Program Files), Steam's libraries, the
//! program that opens `.blend` files, the PATH, the folders of `FAURI_BLENDER_SEARCH` (each a
//! Blender's folder or a folder of such), and what the search of the disks found before.
//!
//! A copy unpacked by hand is in none of those places: [`search`] walks the fixed disks and
//! the user's folder a few folders deep for it (seconds, so it runs when asked for and once by
//! itself) and keeps what it finds in the hub's settings.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::game::{clean, same};
use crate::run::run;
use crate::{toolchain, tools};

/// The oldest Blender the engine works with: older ones cut components without fields out of
/// the export.
pub const MIN: (u32, u32) = (5, 2);

const EXE: &str = std::env::consts::EXE_SUFFIX;

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub exe: PathBuf,
    /// Major and minor; none when the file does not say (it is no Blender, or it does not run).
    pub version: Option<(u32, u32)>,
    /// Where it was found, for the person: "installed", "Steam", "the hub's own"...
    pub from: &'static str,
}

impl Found {
    pub fn fits(&self) -> bool {
        self.version.is_some_and(|version| version >= MIN)
    }

    /// `Blender 5.2`, or `Blender (version unknown)`.
    pub fn name(&self) -> String {
        match self.version {
            Some((major, minor)) => format!("Blender {major}.{minor}"),
            None => "Blender (version unknown)".to_owned(),
        }
    }
}

/// `5.2 or newer`.
pub fn wanted() -> String {
    format!("{}.{} or newer", MIN.0, MIN.1)
}

/// Every Blender found, each once: the ones that fit first, newest first.
pub fn find() -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for (exe, from) in places() {
        if exe.is_file() && !found.iter().any(|known| same(&known.exe, &exe)) {
            found.push(Found { version: version(&exe), exe: clean(&exe), from });
        }
    }
    found.sort_by(|a, b| b.fits().cmp(&a.fits()).then(b.version.cmp(&a.version)));
    found
}

/// The executable as a found one: its version read now.
pub fn look(exe: &Path) -> Found {
    Found { exe: clean(exe), version: version(exe), from: "chosen" }
}

/// Why `exe` cannot be used; nothing when it can.
pub fn refusal(exe: &Path) -> Option<String> {
    let found = look(exe);
    match found.version {
        _ if !exe.is_file() => Some(format!("{} is not a file", exe.display())),
        None => Some(format!("{} does not say it is a Blender (`--version`)", exe.display())),
        Some((major, minor)) if !found.fits() => Some(format!("{} is Blender {major}.{minor}: the engine needs {} (older ones cut components out of the export)", exe.display(), wanted())),
        Some(_) => None,
    }
}

/// Where a Blender may be, in the order a duplicate keeps its first description.
fn places() -> Vec<(PathBuf, &'static str)> {
    let name = format!("blender{EXE}");
    let mut places: Vec<(PathBuf, &'static str)> = Vec::new();
    places.extend(toolchain::managed().ok().map(|exe| (exe, "the hub's own")));
    places.extend(tools::Settings::load().blender.map(|exe| (exe, "chosen")));
    for folder in std::env::var_os("FAURI_BLENDER_SEARCH").iter().flat_map(std::env::split_paths) {
        places.push((folder.join(&name), "unpacked"));
        places.extend(folders(&folder).into_iter().map(|inner| (inner.join(&name), "unpacked")));
    }
    for base in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(PathBuf::from) {
        places.extend(folders(&base.join("Blender Foundation")).into_iter().map(|inner| (inner.join(&name), "installed")));
        let steam = base.join("Steam");
        places.extend(steam_libraries(&steam).into_iter().map(|library| (library.join("steamapps").join("common").join("Blender").join(&name), "Steam")));
    }
    places.extend(opens_blend_files().map(|exe| (exe, "opens .blend files")));
    places.extend(tools::Settings::load().blenders.into_iter().map(|exe| (exe, "found on a disk")));
    places.push((PathBuf::from("/Applications/Blender.app/Contents/MacOS/Blender"), "installed"));
    places.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths).map(|folder| (folder.join(&name), "on the PATH")));
    places
}

/// How deep below a disk's root (and below the user's folder) a Blender is looked for.
const DEPTH: usize = 4;
/// The search gives up after this long (a slow or huge disk): what it found by then stands.
const PATIENCE: Duration = Duration::from_secs(20);
/// Folders no Blender is unpacked into, and big ones.
const SKIPPED: [&str; 9] = ["Windows", "$Recycle.Bin", "ProgramData", "System Volume Information", "AppData", "node_modules", "target", "proc", "sys"];

/// Walks the fixed disks and the user's folder for Blenders unpacked by hand, and keeps what
/// it finds in the hub's settings (from then on [`find`] lists them). The executables found.
pub fn search() -> Vec<PathBuf> {
    let until = Instant::now() + PATIENCE;
    let mut found = Vec::new();
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    for root in disks().into_iter().chain(home) {
        walk(&root, DEPTH, until, &mut found);
    }
    found.sort();
    found.dedup();
    let mut settings = tools::Settings::load();
    (settings.blenders, settings.searched) = (found.clone(), true);
    let _ = settings.save();
    found
}

fn walk(dir: &Path, depth: usize, until: Instant, found: &mut Vec<PathBuf>) {
    let exe = dir.join(format!("blender{EXE}"));
    if exe.is_file() {
        found.push(clean(&exe));
        return;
    }
    if depth == 0 || Instant::now() > until {
        return;
    }
    for item in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        // Not through links: a real folder is reached by its own path.
        if item.file_type().is_ok_and(|kind| kind.is_dir()) && !name.starts_with('.') && !SKIPPED.contains(&name.as_str()) {
            walk(&item.path(), depth - 1, until, found);
        }
    }
}

/// The roots of the fixed disks (not network or removable ones, which may be slow or absent).
#[cfg(windows)]
fn disks() -> Vec<PathBuf> {
    unsafe extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    const FIXED: u32 = 3;
    ('A'..='Z')
        .map(|letter| format!("{letter}:\\"))
        .filter(|root| {
            let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
            // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call.
            unsafe { GetDriveTypeW(wide.as_ptr()) == FIXED }
        })
        .map(PathBuf::from)
        .collect()
}

#[cfg(not(windows))]
fn disks() -> Vec<PathBuf> {
    vec![PathBuf::from("/opt"), PathBuf::from("/usr/local")]
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|item| item.path()).filter(|path| path.is_dir()).collect()
}

/// Steam's own folder and the libraries its `libraryfolders.vdf` names.
fn steam_libraries(steam: &Path) -> Vec<PathBuf> {
    let listed = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let named = listed.lines().filter_map(|line| line.trim().strip_prefix("\"path\"")).map(|rest| PathBuf::from(rest.trim().trim_matches('"').replace("\\\\", "\\")));
    std::iter::once(steam.to_path_buf()).chain(named).collect()
}

/// The Blender that Windows opens `.blend` files with (its launcher's folder has the program).
fn opens_blend_files() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let done = run(Command::new("reg").args(["query", r"HKCR\blendfile\shell\open\command", "/ve"])).ok().filter(|done| done.ok)?;
    let command = done.text.lines().find_map(|line| line.split_once("REG_SZ"))?.1.trim().to_owned();
    let program = command.strip_prefix('"').and_then(|rest| rest.split_once('"')).map_or(command.as_str(), |(program, _)| program);
    Some(Path::new(program).with_file_name(format!("blender{EXE}")))
}

/// The version of the Blender at `exe`: the name of the folder it keeps its own files in
/// (`5.2` beside the program), else what it prints for `--version`.
pub fn version(exe: &Path) -> Option<(u32, u32)> {
    let beside = exe.parent().into_iter().flat_map(folders).filter_map(|folder| parse(&folder.file_name()?.to_string_lossy(), true)).max();
    beside.or_else(|| {
        let done = run(Command::new(exe).arg("--version")).ok()?;
        done.text.lines().find_map(|line| parse(line.trim().strip_prefix("Blender ")?, false))
    })
}

/// `5.2` or `5.2.5 (hash...)` as major and minor; `whole`: nothing may follow the minor.
fn parse(text: &str, whole: bool) -> Option<(u32, u32)> {
    let (major, rest) = text.split_once('.')?;
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    if whole && end != rest.len() {
        return None;
    }
    Some((major.parse().ok()?, rest[..end].parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_read_from_folder_names_and_from_what_blender_prints() {
        assert_eq!(parse("5.2", true), Some((5, 2)));
        assert_eq!(parse("5.2.5 (hash abc built 2026)", false), Some((5, 2)));
        assert_eq!(parse("4.10", true), Some((4, 10)));
        assert_eq!(parse("5.2.datafiles", true), None);
        assert_eq!(parse("portable", true), None);
    }

    #[test]
    fn an_older_blender_does_not_fit() {
        let found = |version| Found { exe: PathBuf::new(), version, from: "installed" };
        assert!(found(Some((5, 2))).fits() && found(Some((6, 0))).fits());
        assert!(!found(Some((5, 1))).fits() && !found(Some((4, 5))).fits() && !found(None).fits());
        assert_eq!(found(Some((4, 5))).name(), "Blender 4.5");
    }

    #[test]
    fn a_walk_finds_unpacked_blenders_and_stops_at_its_depth() {
        let root = std::env::temp_dir().join(format!("fauri-blender-walk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["Tools/Blender/blender-5.2", "a/b/c/d/too-deep", "node_modules/blender", ".hidden/blender"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join(format!("blender{EXE}")), "").unwrap();
        }
        let mut found = Vec::new();
        walk(&root, 3, Instant::now() + PATIENCE, &mut found);
        assert_eq!(found, [clean(&root.join("Tools/Blender/blender-5.2").join(format!("blender{EXE}")))]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_blender_folder_tells_its_version() {
        let root = std::env::temp_dir().join(format!("fauri-blenders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Blender 4.5").join("4.5")).unwrap();
        std::fs::create_dir_all(root.join("Blender 4.5").join("license")).unwrap();
        let exe = root.join("Blender 4.5").join(format!("blender{EXE}"));
        std::fs::write(&exe, "").unwrap();
        assert_eq!(version(&exe), Some((4, 5)));
        assert!(refusal(&exe).is_some_and(|why| why.contains("4.5") && why.contains("5.2")));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
