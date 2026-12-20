//! What the locales folder holds, against what `locales.ron` lists: the game reads only what
//! is listed (an APK cannot list folders), so a file on disk that is not listed is never
//! shown, and a listed one that is missing fails to load.

use std::collections::BTreeMap;
use std::path::Path;

use fauri_locale::Manifest;
use fauri_locale::tools::Finding;

use crate::Locales;

/// The language folders found, each with its `.ftl` tables and its `assets/` files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disk {
    /// Folder name -> table names, sorted.
    pub tables: BTreeMap<String, Vec<String>>,
    /// Folder name -> paths below `<lang>/assets/`, with `/`, sorted.
    pub assets: BTreeMap<String, Vec<String>>,
}

impl Disk {
    pub fn scan(dir: &Path) -> Self {
        let mut disk = Self::default();
        for folder in folders(dir) {
            let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let mut tables: Vec<String> = files(&folder).into_iter().filter_map(|file| file.strip_suffix(".ftl").map(str::to_owned)).collect();
            tables.sort();
            let mut assets = Vec::new();
            every_file(&folder.join("assets"), "", &mut assets);
            assets.sort();
            disk.tables.insert(name.clone(), tables);
            disk.assets.insert(name, assets);
        }
        disk
    }

    /// Every table name some language folder has, sorted.
    pub fn all_tables(&self) -> Vec<String> {
        let mut all: Vec<String> = self.tables.values().flatten().cloned().collect();
        all.sort();
        all.dedup();
        all
    }
}

/// Listed but missing, and present but not listed: tables, language folders, assets.
pub fn check(locales: &Locales, manifest: &Manifest, disk: &Disk) -> Vec<Finding> {
    let mut findings = Vec::new();
    let manifest_file = locales.show(&locales.manifest_file());
    for entry in &manifest.languages {
        let lang = entry.id.to_string();
        let tables = disk.tables.get(&lang).cloned().unwrap_or_default();
        for table in manifest.tables.iter().filter(|table| !tables.contains(table)) {
            let file = locales.show(&locales.table_file(&lang, table));
            findings.push(Finding::error("table-missing", &file, 0, "listed in locales.ron (`tables`) but missing: the game fails to load it (an empty file will do; `fauri loc extract` makes one)".to_owned()).lang(&entry.id));
        }
        for table in tables.iter().filter(|table| !manifest.tables.contains(table)) {
            let file = locales.show(&locales.table_file(&lang, table));
            findings.push(Finding::error("table-unlisted", &file, 0, "not listed in locales.ron (`tables`): the game never reads it (`fauri loc extract` lists it)".to_owned()).lang(&entry.id));
        }
        let assets = disk.assets.get(&lang).cloned().unwrap_or_default();
        for asset in entry.assets.iter().filter(|asset| !assets.contains(asset)) {
            findings.push(Finding::error("asset-missing", &manifest_file, 0, format!("{lang}: `assets` lists {asset}, which {lang}/assets/ does not have")).lang(&entry.id));
        }
        for asset in assets.iter().filter(|asset| !entry.assets.contains(asset)) {
            let file = locales.show(&locales.dir.join(&lang).join("assets").join(asset));
            findings.push(Finding::error("asset-unlisted", &file, 0, format!("not in the `assets` of {lang} in locales.ron: the game never uses it (`fauri loc extract` lists it)")).lang(&entry.id));
        }
    }
    for lang in disk.tables.keys().filter(|lang| !manifest.languages.iter().any(|entry| entry.id.to_string() == **lang)) {
        findings.push(Finding::warning("lang-unlisted", &locales.show(&locales.dir.join(lang)), 0, format!("a folder of texts for a language locales.ron does not list (`fauri loc add {lang}`)")));
    }
    findings
}

fn folders(dir: &Path) -> Vec<std::path::PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<_> = read.flatten().map(|entry| entry.path()).filter(|path| path.is_dir() && !hidden(path)).collect();
    found.sort();
    found
}

fn files(dir: &Path) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    read.flatten().filter(|entry| entry.path().is_file()).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()
}

fn every_file(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if hidden(&path) {
            continue;
        }
        match path.is_dir() {
            true => every_file(&path, &format!("{prefix}{name}/"), out),
            false => out.push(format!("{prefix}{name}")),
        }
    }
}

pub(crate) fn hidden(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'))
}
