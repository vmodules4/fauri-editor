//! Files, zips and hashes for the build steps.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

pub fn fail(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn sha256_of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub fn sha256(file: &Path) -> Result<String, String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut File::open(file).map_err(|error| fail(file, error))?, &mut hash).map_err(|error| fail(file, error))?;
    Ok(hex(&hash.finalize()))
}

/// Every file below `folder`, sorted.
pub fn files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    for item in std::fs::read_dir(folder).map_err(|error| fail(folder, error))?.flatten() {
        let path = item.path();
        if path.is_dir() { found.extend(files(&path)?) } else { found.push(path) }
    }
    found.sort();
    Ok(found)
}

/// `file` below `folder`, with forward slashes.
pub fn relative(folder: &Path, file: &Path) -> String {
    file.strip_prefix(folder).unwrap_or(file).to_string_lossy().replace('\\', "/")
}

/// A program: a file with no extension, or Windows' `.exe`.
pub fn is_program(file: &Path) -> bool {
    file.extension().is_none_or(|extension| extension == "exe")
}

/// Writes `files` (below `folder`) into the zip `to` under their relative names; programs are
/// marked runnable for the systems that ask.
pub fn zip(folder: &Path, files: &[PathBuf], to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new("."))).map_err(|error| fail(to, error))?;
    let mut zip = ZipWriter::new(File::create(to).map_err(|error| fail(to, error))?);
    for file in files {
        let options = SimpleFileOptions::default().unix_permissions(if is_program(file) { 0o755 } else { 0o644 });
        zip.start_file(relative(folder, file), options).map_err(|error| fail(to, error))?;
        let mut bytes = Vec::new();
        File::open(file).and_then(|mut file| file.read_to_end(&mut bytes)).map_err(|error| fail(file, error))?;
        zip.write_all(&bytes).map_err(|error| fail(to, error))?;
    }
    zip.finish().map(|_| ()).map_err(|error| fail(to, error))
}
