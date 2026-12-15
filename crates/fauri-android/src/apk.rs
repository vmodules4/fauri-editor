//! `fauri android build`: the application library built for Android, then packed, aligned and
//! signed into `<project>/dist/<apk>`, and installed on the connected device if asked.
//!
//! Online play (EOS) comes in when the project's `.eos/` (or `FAURI_EOS_DIR`) has it, never
//! committed: `android/classes.dex` and `android/libs/<abi>/libEOSSDK.so` (from the engine's
//! `fauri-online-eos/android/build-dex.ps1`) and the product settings `assets/eos.env`, which
//! end up inside the APK: such an APK is for the developer's own devices only.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use fauri_editor_api::android::AndroidBuild;

use crate::cargo::metadata;
use crate::pack::{Contents, pack};
use crate::sdk::Sdk;
use crate::{check, status};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Release,
    /// The workspace's `quest-dev` profile: release without the whole-program pass,
    /// incremental. To try a change on the device; a player gets the release one.
    Fast,
    Debug,
}

impl Profile {
    fn folder(self) -> &'static str {
        match self {
            Profile::Release => "release",
            Profile::Fast => "quest-dev",
            Profile::Debug => "debug",
        }
    }
}

pub struct Options {
    pub profile: Profile,
    /// The build's own when none.
    pub abi: Option<String>,
    pub install: bool,
}

/// The project's EOS files, when all are there.
pub struct Online {
    pub dex: PathBuf,
    pub libs: PathBuf,
    pub assets: PathBuf,
}

fn online(project: &Path, abi: &str) -> Option<Online> {
    let eos = std::env::var_os("FAURI_EOS_DIR").map(PathBuf::from).unwrap_or_else(|| project.join(".eos"));
    let found = Online { dex: eos.join("android/classes.dex"), libs: eos.join("android/libs"), assets: eos.join("assets") };
    (found.dex.is_file() && found.assets.join("eos.env").is_file() && found.libs.join(abi).join("libEOSSDK.so").is_file()).then_some(found)
}

fn triple(abi: &str) -> Result<&'static str, String> {
    match abi {
        "arm64-v8a" => Ok("aarch64-linux-android"),
        "x86_64" => Ok("x86_64-linux-android"),
        _ => Err(format!("unknown ABI {abi}: arm64-v8a or x86_64")),
    }
}

/// Builds the APK; its path.
pub fn build(project: &Path, assets: &Path, build: &AndroidBuild, options: &Options) -> Result<PathBuf, String> {
    let abi = options.abi.clone().unwrap_or_else(|| build.abi.clone());
    let triple = triple(&abi)?;
    let workspace = project.join(&build.workspace);
    let meta = metadata(&workspace, &build.package)?;
    let target = meta.target_dir.join("android");
    let mut sdk = Sdk::find()?;
    sdk.without_spaces(&target.join("ndk"))?;
    println!("SDK  {}\nNDK  {}\nJDK  {}", sdk.sdk.display(), sdk.ndk.display(), sdk.jdk.display());

    let clock = Instant::now();
    let tools = sdk.toolchain().join("bin");
    let wrapper = |name: &str| tools.join(format!("{triple}{}-{name}{}", build.api_level, if cfg!(windows) { ".cmd" } else { "" }));
    let under = triple.replace('-', "_");
    let mut cargo = Command::new("cargo");
    cargo.args(["build", "--manifest-path"]).arg(&workspace).arg("--target-dir").arg(&target).args(["-p", &build.package, "--lib", "--target", triple]);
    match options.profile {
        Profile::Release => cargo.arg("--release"),
        Profile::Fast => cargo.args(["--profile", "quest-dev"]),
        Profile::Debug => &mut cargo,
    };
    cargo.env(format!("CARGO_TARGET_{}_LINKER", under.to_uppercase()), wrapper("clang")).env(format!("CC_{under}"), wrapper("clang")).env(format!("CXX_{under}"), wrapper("clang++"));
    cargo.env(format!("AR_{under}"), tools.join(format!("llvm-ar{}", std::env::consts::EXE_SUFFIX))).env("ANDROID_NDK_HOME", &sdk.ndk).env("ANDROID_NDK_ROOT", &sdk.ndk);
    check(status(&mut cargo)?, "cargo build")?;
    println!("cargo    {} s", clock.elapsed().as_secs());

    let library = target.join(triple).join(options.profile.folder()).join(format!("lib{}.so", build.library()));
    let online = build.online.then(|| online(project, &abi)).flatten();
    if build.online {
        println!("online   {}", if online.is_some() { "EOS from .eos/" } else { "no EOS files in .eos/: LAN only" });
    }
    let apk = project.join("dist").join(build.apk_name(&abi));
    let contents = Contents { library, abi: abi.clone(), triple, libs: meta.libs, manifest: project.join(&build.manifest), assets: assets.to_path_buf(), keystore: project.join(&build.keystore), permissions: build.online_permissions.clone() };
    pack(&sdk, &target.join(format!("apk-{}", build.name)), &contents, online.as_ref(), &apk)?;

    if options.install {
        let adb = sdk.adb();
        check(status(Command::new(&adb).args(["install", "-r"]).arg(&apk))?, "adb install")?;
        let _ = status(Command::new(&adb).args(["shell", "appops", "set", &build.app_id, "PLAY_AUDIO", "allow"]));
        let _ = status(Command::new(&adb).args(["shell", "am", "start", "-n", &format!("{}/android.app.NativeActivity", build.app_id)]));
    }
    Ok(apk)
}
