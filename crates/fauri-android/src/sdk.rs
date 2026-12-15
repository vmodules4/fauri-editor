//! Where the Android tools are: the SDK (build-tools, a platform, adb), the NDK and a JDK.
//! Each is taken from its variable when it is set (`ANDROID_HOME` / `ANDROID_SDK_ROOT`,
//! `ANDROID_NDK_HOME` / `ANDROID_NDK_ROOT`, `JAVA_HOME`), else from the user's `Android/Sdk`,
//! else from a Unity editor with Android Build Support, which brings all three.

use std::path::{Path, PathBuf};

const EXE: &str = std::env::consts::EXE_SUFFIX;

pub struct Sdk {
    pub sdk: PathBuf,
    pub ndk: PathBuf,
    pub jdk: PathBuf,
    /// The newest `build-tools/<version>`.
    pub build_tools: PathBuf,
    /// The newest platform's `android.jar`.
    pub platform_jar: PathBuf,
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|path| !path.as_os_str().is_empty())
}

/// The folders in `dir`, the newest version first (`34.0.0` before `9.0.0`).
fn newest_first(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|item| item.path()).filter(|path| path.is_dir()).collect();
    let key = |path: &PathBuf| -> Vec<u64> { path.file_name().unwrap_or_default().to_string_lossy().split(|c: char| !c.is_ascii_digit()).filter_map(|part| part.parse().ok()).collect() };
    found.sort_by_key(|path| std::cmp::Reverse(key(path)));
    found
}

/// The newest Unity editor's Android player folder that has an NDK.
fn unity() -> Option<PathBuf> {
    let editors = if cfg!(windows) { PathBuf::from(r"C:\Program Files\Unity\Hub\Editor") } else { PathBuf::from("/Applications/Unity/Hub/Editor") };
    newest_first(&editors).into_iter().map(|editor| editor.join("Editor/Data/PlaybackEngines/AndroidPlayer")).find(|player| player.join("NDK/source.properties").is_file())
}

impl Sdk {
    pub fn find() -> Result<Self, String> {
        let unity = unity();
        let in_unity = |sub: &str| unity.as_ref().map(|player| player.join(sub));
        let sdk = [var("ANDROID_HOME"), var("ANDROID_SDK_ROOT"), var("LOCALAPPDATA").map(|base| base.join("Android/Sdk")), in_unity("SDK")].into_iter().flatten().find(|dir| dir.is_dir()).ok_or("Android SDK not found: set ANDROID_HOME")?;
        let ndk = [var("ANDROID_NDK_HOME"), var("ANDROID_NDK_ROOT"), in_unity("NDK")].into_iter().flatten().find(|dir| dir.is_dir()).or_else(|| newest_first(&sdk.join("ndk")).into_iter().next()).ok_or("Android NDK not found: set ANDROID_NDK_HOME")?;
        // apksigner needs a JDK; the one Unity brings is known to work with these build-tools.
        let jdk = [in_unity("OpenJDK"), var("JAVA_HOME")].into_iter().flatten().find(|dir| dir.is_dir()).ok_or("JDK not found: set JAVA_HOME")?;
        let build_tools = newest_first(&sdk.join("build-tools")).into_iter().next().ok_or("the Android SDK has no build-tools")?;
        let platform_jar = newest_first(&sdk.join("platforms")).into_iter().map(|dir| dir.join("android.jar")).find(|jar| jar.is_file()).ok_or("the Android SDK has no platform (android.jar)")?;
        Ok(Self { sdk, ndk, jdk, build_tools, platform_jar })
    }

    /// The NDK's compilers and binary tools.
    pub fn toolchain(&self) -> PathBuf {
        let host = if cfg!(windows) { "windows-x86_64" } else if cfg!(target_os = "macos") { "darwin-x86_64" } else { "linux-x86_64" };
        self.ndk.join("toolchains/llvm/prebuilt").join(host)
    }

    /// A program of the build-tools (`apksigner` is a script).
    pub fn build_tool(&self, name: &str) -> PathBuf {
        let file = match (name, cfg!(windows)) {
            ("apksigner", true) => "apksigner.bat".to_owned(),
            _ => format!("{name}{EXE}"),
        };
        self.build_tools.join(file)
    }

    pub fn adb(&self) -> PathBuf {
        self.sdk.join("platform-tools").join(format!("adb{EXE}"))
    }

    /// The NDK reached through `link` when its path has a space: the C compiler wrappers and
    /// cc-rs break on one ("Program Files").
    pub fn without_spaces(&mut self, link: &Path) -> Result<(), String> {
        if !self.ndk.to_string_lossy().contains(' ') {
            return Ok(());
        }
        if !link.exists() {
            std::fs::create_dir_all(link.parent().unwrap_or(link)).map_err(|error| error.to_string())?;
            link_folder(&self.ndk, link)?;
        }
        self.ndk = link.to_path_buf();
        Ok(())
    }
}

#[cfg(windows)]
fn link_folder(to: &Path, link: &Path) -> Result<(), String> {
    // `mklink` takes a `/` for the start of a switch.
    let native = |path: &Path| path.to_string_lossy().replace('/', "\\");
    let done = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(native(link)).arg(native(to)).output().map_err(|error| error.to_string())?;
    done.status.success().then_some(()).ok_or_else(|| format!("cannot link {} to {}: {}", link.display(), to.display(), String::from_utf8_lossy(&done.stderr).trim()))
}

#[cfg(not(windows))]
fn link_folder(to: &Path, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(to, link).map_err(|error| error.to_string())
}

/// adb alone (sending assets, measuring): from the SDK as above, else `ADB`, else the PATH.
pub fn adb() -> Result<PathBuf, String> {
    let exe = format!("adb{EXE}");
    let unity = unity().map(|player| player.join("SDK/platform-tools").join(&exe));
    let sdks = [var("ANDROID_HOME"), var("ANDROID_SDK_ROOT"), var("LOCALAPPDATA").map(|base| base.join("Android/Sdk"))];
    let path = var("PATH").map(|paths| std::env::split_paths(&paths).map(|folder| folder.join(&exe)).collect::<Vec<_>>()).unwrap_or_default();
    var("ADB").into_iter().chain(sdks.into_iter().flatten().map(|sdk| sdk.join("platform-tools").join(&exe))).chain(unity).chain(path).find(|file| file.is_file()).ok_or_else(|| "adb is not found: install the Android SDK platform tools, or set ADB".to_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_is_linked_whichever_way_its_path_is_written() {
        let root = std::env::temp_dir().join(format!("fauri-android-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("with space/inner")).unwrap();
        std::fs::write(root.join("with space/inner/file"), "x").unwrap();
        let base = root.to_string_lossy().replace('\\', "/");
        super::link_folder(format!("{base}/with space/inner").as_ref(), format!("{base}/link").as_ref()).unwrap();
        assert!(root.join("link/file").is_file());
        let _ = std::fs::remove_dir(root.join("link"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
