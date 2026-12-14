//! The Android devices connected to this machine (a headset on USB, or one reached with
//! `adb connect`), as `adb devices -l` lists them. `adb` is looked for in `ADB`, the Android
//! SDK (`ANDROID_HOME`, `ANDROID_SDK_ROOT`, the user's `Android/Sdk`), the SDK a Unity editor
//! brought, then on the PATH. Asking starts adb's own background server if none runs.

use std::path::PathBuf;
use std::process::Command;

use crate::run::run;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub serial: String,
    /// `device` when it can be used; `unauthorized` until debugging is allowed on it.
    pub state: String,
    pub model: String,
}

impl Device {
    pub fn ready(&self) -> bool {
        self.state == "device"
    }
}

pub fn adb() -> Result<PathBuf, String> {
    let exe = format!("adb{}", std::env::consts::EXE_SUFFIX);
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut places: Vec<PathBuf> = var("ADB").into_iter().collect();
    let sdks = [var("ANDROID_HOME"), var("ANDROID_SDK_ROOT"), var("LOCALAPPDATA").map(|base| base.join("Android").join("Sdk"))];
    places.extend(sdks.into_iter().flatten().map(|sdk| sdk.join("platform-tools").join(&exe)));
    // A Unity editor with Android support has an SDK of its own.
    let unity = PathBuf::from(r"C:\Program Files\Unity\Hub\Editor");
    for editor in std::fs::read_dir(unity).into_iter().flatten().flatten() {
        places.push(editor.path().join(r"Editor\Data\PlaybackEngines\AndroidPlayer\SDK\platform-tools").join(&exe));
    }
    places.extend(var("PATH").iter().flat_map(std::env::split_paths).map(|folder| folder.join(&exe)));
    places.into_iter().find(|file| file.is_file()).ok_or_else(|| "adb is not found: install the Android SDK platform tools, or set ADB to adb's executable".to_owned())
}

pub fn list() -> Result<Vec<Device>, String> {
    let done = run(Command::new(adb()?).args(["devices", "-l"]))?;
    if !done.ok {
        return Err(format!("adb devices failed:\n{}", done.tail(3)));
    }
    Ok(parse(&done.text))
}

fn parse(text: &str) -> Vec<Device> {
    let device = |line: &str| {
        let mut words = line.split_whitespace();
        let (serial, state) = (words.next()?, words.next()?);
        let model = words.find_map(|word| word.strip_prefix("model:")).unwrap_or_default().replace('_', " ");
        (!line.starts_with('*') && !line.starts_with("List of")).then(|| Device { serial: serial.to_owned(), state: state.to_owned(), model })
    };
    text.lines().filter_map(device).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_read() {
        let text = "* daemon not running; starting now at tcp:5037\n* daemon started successfully\nList of devices attached\n2G0YC5ZF8T00AB         device product:eureka model:Quest_3 device:eureka transport_id:1\n192.168.1.7:5555       unauthorized transport_id:2\n\n";
        let devices = parse(text);
        assert_eq!(devices, [Device { serial: "2G0YC5ZF8T00AB".into(), state: "device".into(), model: "Quest 3".into() }, Device { serial: "192.168.1.7:5555".into(), state: "unauthorized".into(), model: String::new() }]);
        assert!(devices[0].ready() && !devices[1].ready());
    }
}
