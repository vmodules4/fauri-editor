//! Making a Blender ready for the engine. The add-ons the engine needs are put into whatever
//! Blender is used ([`prepare`], [`choose`]): Skein and Fauri Export, the latter copied from
//! this build so it is never older than the hub - a Blender already on the machine
//! (`blenders`) gets nothing else. For a machine without one the hub installs its own
//! ([`install`]): a pinned version unpacked into the hub's folder (`fauri-hub/tools` in the
//! user's local app data; `FAURI_TOOLS_DIR` names another) with its settings beside it (a
//! `portable` folder: nothing of another Blender on the machine is touched).
//!
//! Archives are looked for in `FAURI_TOOLS_DOWNLOADS` (a folder with the files, for machines
//! without the network), then in the hub's own download folder, and only then downloaded
//! (by the system's `curl`); a downloaded file must have the SHA-256 written here.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sha2::{Digest, Sha256};

use crate::follow::unpack;
use crate::run::run;
use crate::step::{Say, Step, megabytes, within};
use crate::tools::{self, Settings};

pub struct Archive {
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    /// What it is, for the person who is asked to wait.
    pub name: &'static str,
    pub bytes: u64,
    /// How many files and folders are in it.
    pub files: u32,
}

impl Archive {
    /// Its size, for the person.
    pub fn size(&self) -> String {
        if self.bytes < 1024 * 1024 { format!("{} KB", self.bytes.div_ceil(1024)) } else { format!("{} MB", self.bytes.div_ceil(1024 * 1024)) }
    }
}

pub const BLENDER_VERSION: &str = "5.2.5";
pub const BLENDER: Archive = Archive {
    file: "blender-5.2.5-windows-x64.zip",
    url: "https://download.blender.org/release/Blender5.2/blender-5.2.5-windows-x64.zip",
    sha256: "1fad54a676c3bb08fdcb5a2ae1eaaf02f8c492af02bd5ca292bcdbb28b6bb29a",
    name: "Blender",
    bytes: 405_726_688,
    files: 7504,
};
pub const SKEIN: Archive = Archive {
    file: "bevy_skein-0.1.16.zip",
    url: "https://bevyskein.dev/releases/bevy_skein-0.1.16.zip",
    sha256: "64fd7669927432a06119dd3082e868840ccdb840f4cd114c8f9ae6b24e06e8f1",
    name: "Skein",
    bytes: 32_839,
    files: 17,
};

/// The hub's folder for the programs it installs: `FAURI_TOOLS_DIR`, else `fauri-hub/tools` in the
/// user's local app data.
pub fn folder() -> Result<PathBuf, String> {
    if let Some(chosen) = std::env::var_os("FAURI_TOOLS_DIR").filter(|folder| !folder.is_empty()) {
        return Ok(PathBuf::from(chosen));
    }
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).map(PathBuf::from).ok_or("no folder for the hub's programs (LOCALAPPDATA)")?;
    Ok(tools::hub_folder(&base).join("tools"))
}

/// The executable of the Blender the hub installs, installed or not.
pub fn managed() -> Result<PathBuf, String> {
    Ok(folder()?.join(BLENDER.file.trim_end_matches(".zip")).join(format!("blender{}", std::env::consts::EXE_SUFFIX)))
}

/// Windows' own program of that name (its `tar` unpacks zip archives; another `tar` earlier on
/// the PATH may not).
pub(crate) fn system(name: &str) -> PathBuf {
    let own = std::env::var_os("SystemRoot").map(|root| PathBuf::from(root).join("System32").join(format!("{name}.exe"))).filter(|file| file.is_file());
    own.unwrap_or_else(|| PathBuf::from(name))
}

/// Downloads `url` into `to` (through a `.part` file beside it); `seen` hears how many bytes
/// are there, a few times a second.
pub(crate) fn download_with(url: &str, to: &Path, seen: &mut dyn FnMut(u64)) -> Result<(), String> {
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new("."))).map_err(|error| error.to_string())?;
    let part = to.with_extension("part");
    let _ = std::fs::remove_file(&part);
    let mut curl = Command::new(system("curl"));
    // `FAURI_DOWNLOAD_RATE` (testing: `200k`) slows the download down, to see it go.
    if let Ok(rate) = std::env::var("FAURI_DOWNLOAD_RATE") {
        curl.arg("--limit-rate").arg(rate);
    }
    curl.args(["--location", "--fail", "--silent", "--show-error", "--output"]).arg(&part).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    crate::run::quiet(&mut curl);
    let mut child = curl.spawn().map_err(|error| format!("cannot start curl: {error}"))?;
    let status = loop {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(status) => break status,
            None => {
                seen(std::fs::metadata(&part).map_or(0, |meta| meta.len()));
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
        }
    };
    if !status.success() {
        let mut why = String::new();
        let _ = child.stderr.take().map(|mut errors| errors.read_to_string(&mut why));
        let _ = std::fs::remove_file(&part);
        return Err(format!("downloading {url} failed: {}", why.trim()));
    }
    std::fs::rename(&part, to).map_err(|error| error.to_string())
}

pub(crate) fn download(url: &str, to: &Path) -> Result<(), String> {
    download_with(url, to, &mut |_| {})
}

/// The archive on this machine, downloaded when it is nowhere yet.
pub(crate) fn fetch(archive: &Archive, say: Say) -> Result<PathBuf, String> {
    let given = std::env::var_os("FAURI_TOOLS_DOWNLOADS").map(|folder| PathBuf::from(folder).join(archive.file)).filter(|file| file.is_file());
    let kept = folder()?.join("download").join(archive.file);
    if let Some(file) = given.or_else(|| kept.is_file().then(|| kept.clone())) {
        return verified(archive, file);
    }
    let downloading = |bytes: u64| Step::new(format!("Downloading {}: {}", archive.name, megabytes(bytes, archive.bytes)), bytes as f32 / archive.bytes as f32);
    download_with(archive.url, &kept, &mut |bytes| say(downloading(bytes)))?;
    say(downloading(archive.bytes));
    verified(archive, kept)
}

/// The file's SHA-256, in small letters.
pub(crate) fn sha256(file: &Path) -> Result<String, String> {
    let mut hash = Sha256::new();
    let mut read = std::fs::File::open(file).map_err(|error| format!("{}: {error}", file.display()))?;
    std::io::copy(&mut read, &mut hash).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The file, when its SHA-256 is the archive's.
fn verified(archive: &Archive, file: PathBuf) -> Result<PathBuf, String> {
    match sha256(&file)? {
        hash if hash == archive.sha256 => Ok(file),
        hash => Err(format!("{} is not the file expected (SHA-256 {hash}): delete it and try again", file.display())),
    }
}

/// Makes `blender` (one already on the machine) the Blender in use: it must be new enough,
/// and only the add-ons are put into it.
pub fn choose(blender: &Path, say: Say) -> Result<(), String> {
    if let Some(why) = crate::blenders::refusal(blender) {
        return Err(why);
    }
    say(Step::unknown("Putting the add-ons in"));
    prepare(blender, say)?;
    let mut settings = Settings::load();
    settings.blender = Some(crate::game::clean(blender));
    settings.save()
}

/// Installs the hub's Blender (when it is not there yet), prepares it and makes it the one
/// in use; its executable.
pub fn install(say: Say) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err(format!("the hub installs Blender on Windows only: install Blender {} and choose it (`fauri set blender <file>`)", crate::blenders::wanted()));
    }
    let blender = managed()?;
    if !blender.is_file() {
        let archive = fetch(&BLENDER, &mut within(say, 0.0, 0.6))?;
        unpack(&archive, &folder()?, 0, BLENDER.files, BLENDER.name, &mut within(say, 0.6, 0.9))?;
        if !blender.is_file() {
            return Err(format!("{} was unpacked, but Blender is not where it should be", archive.display()));
        }
        // Its settings and add-ons stay in its own folder.
        std::fs::create_dir_all(blender.with_file_name("portable")).map_err(|error| error.to_string())?;
    }
    choose(&blender, &mut within(say, 0.9, 1.0))?;
    Ok(blender)
}

/// What a prepared Blender was prepared with: the add-on's files and the `fauri` it calls.
fn mark(blender: &Path) -> Result<String, String> {
    let addon = tools::scripts()?.join("engine_export");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&addon).map_err(|error| format!("{}: {error}", addon.display()))?.flatten().map(|item| item.path()).filter(|file| file.is_file()).collect();
    files.sort();
    let fauri = tools::fauri().unwrap_or_default();
    // The same Blender however its path is spelled.
    Ok(format!("{}|{}|{}", crate::game::clean(blender).display(), fauri.display(), crate::lock::fingerprint(&fauri, &files).unwrap_or_default()))
}

/// Whether `blender` has the add-ons of this very build ([`prepare`] has nothing to do).
pub fn prepared(blender: &Path) -> bool {
    mark(blender).is_ok_and(|mark| Settings::load().prepared.as_deref() == Some(mark.as_str()))
}

/// Puts Skein and this build's Fauri Export into `blender` and turns them on, unless that was
/// done already with these very files. Skein (33 KB) is downloaded when that Blender has none.
pub fn prepare(blender: &Path, say: Say) -> Result<(), String> {
    let mark = mark(blender)?;
    let mut settings = Settings::load();
    if settings.prepared.as_deref() == Some(mark.as_str()) {
        return Ok(());
    }
    if let Some(why) = crate::blenders::refusal(blender) {
        return Err(why);
    }
    let scripts = tools::scripts()?;
    let setup = |skein: &Path| -> Result<crate::run::Output, String> {
        let mut command = tools::blender_command(blender);
        command.env("FAURI_SESSION_JOB", "1").args(["--background", "--python-exit-code", "1", "--python"]).arg(scripts.join("setup_blender.py")).arg("--").arg(scripts.join("engine_export"));
        run(command.arg(tools::fauri().unwrap_or_default()).arg(skein))
    };
    let mut done = setup(Path::new(""))?;
    if done.text.contains("SKEIN MISSING") {
        done = setup(&fetch(&SKEIN, say)?)?;
    }
    if !done.ok || !done.text.contains("PREPARED") {
        return Err(format!("setting up Blender's add-ons failed:\n{}", done.tail(8)));
    }
    settings.prepared = Some(mark);
    settings.save()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_is_hashed() {
        let file = std::env::temp_dir().join(format!("fauri-sha256-{}", std::process::id()));
        std::fs::write(&file, "abc").unwrap();
        assert_eq!(super::sha256(&file).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        std::fs::remove_file(&file).unwrap();
    }
}
