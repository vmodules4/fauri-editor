//! A fixture copied to a fresh folder (the tests change files), and tiny fonts made here.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// A copy of `tests/fixtures/<name>` in a new folder of the system's temp folder.
pub fn fixture(name: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    let to = scratch(name);
    copy(&from, &to);
    to
}

/// An empty new folder for one test.
pub fn scratch(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("fauri-loc-{}-{}-{name}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        match entry.path().is_dir() {
            true => copy(&entry.path(), &target),
            false => {
                std::fs::copy(entry.path(), &target).unwrap();
            }
        }
    }
}

/// Every file below `dir` with its text, for "a second run changes nothing".
pub fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        match entry.path().is_dir() {
            true => out.extend(snapshot(&entry.path())),
            false => out.push((entry.path(), std::fs::read(entry.path()).unwrap())),
        }
    }
    out.sort();
    out
}

/// Latin letters, digits and common signs.
pub fn latin() -> String {
    ('a'..='z').chain('A'..='Z').chain('0'..='9').chain(" .,!?-+%'\"()<>:;".chars()).collect()
}

/// A TrueType font that has exactly `letters` (no outlines: only which letters it has).
pub fn font(letters: &str) -> Vec<u8> {
    let mut letters: Vec<char> = letters.chars().collect();
    letters.sort_unstable();
    letters.dedup();
    let glyphs = letters.len() as u16 + 1;
    let mut cmap = Vec::new();
    for value in [0u16, 1, 3, 10] {
        cmap.extend(value.to_be_bytes());
    }
    cmap.extend(12u32.to_be_bytes());
    let groups: Vec<u8> = letters.iter().enumerate().flat_map(|(index, ch)| [*ch as u32, *ch as u32, index as u32 + 1].into_iter().flat_map(u32::to_be_bytes)).collect();
    cmap.extend(12u16.to_be_bytes());
    cmap.extend(0u16.to_be_bytes());
    cmap.extend((16 + groups.len() as u32).to_be_bytes());
    cmap.extend(0u32.to_be_bytes());
    cmap.extend((letters.len() as u32).to_be_bytes());
    cmap.extend(groups);
    let mut head = Vec::new();
    head.extend(0x0001_0000u32.to_be_bytes());
    head.extend([0u8; 8]);
    head.extend(0x5F0F_3CF5u32.to_be_bytes());
    head.extend(0u16.to_be_bytes());
    head.extend(1000u16.to_be_bytes());
    head.extend([0u8; 16]);
    for value in [0i16, -200, 1000, 800, 0, 8, 2, 0, 0] {
        head.extend(value.to_be_bytes());
    }
    let mut hhea = 0x0001_0000u32.to_be_bytes().to_vec();
    for value in [800i16, -200, 0, 1000, 0, 0, 1000, 1, 0, 0, 0, 0, 0, 0, 0] {
        hhea.extend(value.to_be_bytes());
    }
    hhea.extend(glyphs.to_be_bytes());
    let mut maxp = 0x0000_5000u32.to_be_bytes().to_vec();
    maxp.extend(glyphs.to_be_bytes());
    let tables = [(*b"cmap", cmap), (*b"head", head), (*b"hhea", hhea), (*b"maxp", maxp)];
    let mut out = 0x0001_0000u32.to_be_bytes().to_vec();
    out.extend((tables.len() as u16).to_be_bytes());
    out.extend([0u8; 6]);
    let mut body = Vec::new();
    for (tag, data) in &tables {
        out.extend(tag);
        out.extend(0u32.to_be_bytes());
        out.extend(((12 + 16 * tables.len() + body.len()) as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        body.extend(data);
        body.resize(body.len().next_multiple_of(4), 0);
    }
    out.extend(body);
    out
}

/// The project turns off the engine's default font (Noto Sans), so only its own fonts count.
pub fn no_engine_font(project: &Path) {
    std::fs::write(project.join("Cargo.toml"), "[dependencies]\nfauri-ui-core = { version = \"0.3\", default-features = false }\n").unwrap();
}

/// Writes a font with `letters` to `assets/<file>` of a project.
pub fn put_font(project: &Path, file: &str, letters: &str) {
    let path = project.join("assets").join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, font(letters)).unwrap();
}
