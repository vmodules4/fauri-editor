//! `fauri android push`: changed asset files to the installed app, without a new APK. The app
//! (fauri-shell-xr with the `devassets` flag) reads them before its own and shows the scenes
//! again as their files change.
//!
//! Which files: those that differ from git `since` (`HEAD`: what is not committed yet,
//! untracked files too), or every file with `all`; a file sent before with the same content
//! is not sent again. Over Wi-Fi: `adb connect <headset ip>:5555` once, then that as the
//! device. The flag is added to the app's flags property if missing; that takes a restart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{check, output, status};

pub struct Push {
    pub app_id: String,
    pub flags_property: String,
    pub assets: PathBuf,
    pub since: String,
    pub all: bool,
    pub device: Option<String>,
    pub restart: bool,
    /// Empties the folder on the device instead: the app shows its own assets again.
    pub clear: bool,
}

/// adb for one device.
pub struct Adb {
    exe: PathBuf,
    device: Option<String>,
}

impl Adb {
    pub fn new(device: Option<String>) -> Result<Self, String> {
        Ok(Self { exe: crate::sdk::adb()?, device })
    }

    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.exe);
        if let Some(device) = &self.device {
            command.args(["-s", device]);
        }
        command
    }

    pub fn run(&self, args: &[&str]) -> Result<(), String> {
        check(status(self.command().args(args))?, &format!("adb {}", args.join(" ")))
    }

    pub fn text(&self, args: &[&str]) -> Result<String, String> {
        output(self.command().args(args)).map(|text| text.trim().to_owned())
    }

    pub fn ready(&self) -> Result<(), String> {
        let state = self.text(&["get-state"]).unwrap_or_default();
        (state == "device").then_some(()).ok_or_else(|| "no headset: plug it in (and allow USB debugging in it), or `adb connect <ip>:5555` and give that as the device".to_owned())
    }
}

/// Where what was sent is remembered (path and hash).
fn state_file(app_id: &str) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_STATE_HOME")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("fauri-quest").join(format!("pushed-{app_id}.txt"))
}

fn changed(assets: &Path, since: &str) -> Result<Vec<String>, String> {
    let git = |args: &[&str]| output(Command::new("git").arg("-C").arg(assets).args(args));
    let mut files: Vec<String> = git(&["diff", "--name-only", "--relative", since, "--", "."])?.lines().chain(git(&["ls-files", "--others", "--exclude-standard"])?.lines()).map(str::to_owned).filter(|line| !line.is_empty()).collect();
    files.sort();
    files.dedup();
    Ok(files)
}

fn every(assets: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![assets.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for item in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if item.path().is_dir() {
                folders.push(item.path());
            } else if let Ok(relative) = item.path().strip_prefix(assets) {
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

pub fn push(push: &Push) -> Result<(), String> {
    let adb = Adb::new(push.device.clone())?;
    adb.ready()?;
    let remote = format!("/sdcard/Android/data/{}/files/assets", push.app_id);
    let state = state_file(&push.app_id);
    if push.clear {
        adb.run(&["shell", "rm", "-rf", &remote])?;
        let _ = std::fs::remove_file(&state);
        println!("cleared {remote}");
        return Ok(());
    }
    let files = if push.all { every(&push.assets) } else { changed(&push.assets, &push.since)? };
    let mut sent: BTreeMap<String, String> = std::fs::read_to_string(&state).unwrap_or_default().lines().filter_map(|line| line.split_once('\t')).map(|(path, hash)| (path.to_owned(), hash.to_owned())).collect();
    let mut count = 0;
    for file in files {
        let local = push.assets.join(&file);
        let Ok(bytes) = std::fs::read(&local) else {
            // Gone here: gone there too (the app's own file shows again).
            if sent.remove(&file).is_some() {
                adb.run(&["shell", "rm", "-f", &format!("{remote}/{file}")])?;
                println!("removed {file}");
            }
            continue;
        };
        let hash = blake3::hash(&bytes).to_hex().to_string();
        if sent.get(&file) == Some(&hash) {
            continue;
        }
        check(status(adb.command().arg("push").arg(&local).arg(format!("{remote}/{file}")).stdout(std::process::Stdio::null()))?, "adb push")?;
        sent.insert(file.clone(), hash);
        count += 1;
        println!("sent {file}");
    }
    let _ = std::fs::create_dir_all(state.parent().unwrap_or(Path::new(".")));
    let _ = std::fs::write(&state, sent.iter().map(|(path, hash)| format!("{path}\t{hash}\n")).collect::<String>());
    println!("{count} file(s) sent to {remote}");

    // The app reads the folder only with the `devassets` flag.
    let flags = adb.text(&["shell", "getprop", &push.flags_property])?;
    if !flags.split(',').any(|flag| flag == "devassets" || flag.starts_with("devassets=")) {
        let flags: Vec<&str> = flags.split(',').filter(|flag| !flag.is_empty()).chain(["devassets"]).collect();
        let flags = flags.join(",");
        adb.run(&["shell", "setprop", &push.flags_property, &flags])?;
        println!("flags: {flags} (the app reads them when it starts)");
        if !push.restart {
            println!("restart the app once (--restart) so that it reads the folder");
        }
    }
    if push.restart {
        adb.run(&["shell", "am", "force-stop", &push.app_id])?;
        adb.run(&["shell", "am", "start", "-n", &format!("{}/android.app.NativeActivity", push.app_id)])?;
        println!("restarted {}", push.app_id);
    }
    Ok(())
}
