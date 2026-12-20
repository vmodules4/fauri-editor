//! `fauri android build`: the application library built for Android, then packed, aligned and
//! signed into `<project>/dist/<apk>`, and installed on the connected device if asked.
//!
//! Online play comes in when a crate the application links names a folder of the project for
//! its files (`cargo.rs`: a vendor's SDK and the product's settings, never committed) and the
//! folder has them: its `android/classes.dex`, `android/libs/<abi>/` and `assets/` end up inside
//! the APK. With the product's keys in it, such an APK is for the developer's own devices only.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use fauri_editor_api::android::AndroidBuild;

use crate::cargo::{ProjectFiles, metadata};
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
    /// The application's name per language (id, name), the source first (`fauri_loc::app_names`).
    pub app_names: Vec<(String, String)>,
}

/// The files of a project's folder a linked crate names, when all it needs are there.
pub struct Online {
    pub dex: PathBuf,
    pub libs: PathBuf,
    pub assets: PathBuf,
}

fn online(project: &Path, abi: &str, files: &[ProjectFiles]) -> Option<Online> {
    let folder = files.iter().find_map(|files| files.found(project, abi))?;
    Some(Online { dex: folder.join("android/classes.dex"), libs: folder.join("android/libs"), assets: folder.join("assets") })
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
    let online = build.online.then(|| online(project, &abi, &meta.files)).flatten();
    if build.online {
        let folders = meta.files.iter().map(|files| files.folder.as_str()).collect::<Vec<_>>().join(", ");
        match (&online, meta.files.is_empty()) {
            (Some(online), _) => println!("online   files from {}", online.assets.parent().unwrap_or(project).display()),
            (None, true) => println!("online   no linked crate names files for it: without online play"),
            (None, false) => println!("online   the files are not in {folders}: without online play"),
        }
    }
    let apk = project.join("dist").join(build.apk_name(&abi));
    let contents = Contents { library, abi: abi.clone(), triple, libs: meta.libs, manifest: project.join(&build.manifest), assets: assets.to_path_buf(), keystore: project.join(&build.keystore), permissions: build.online_permissions.clone(), app_names: options.app_names.clone() };
    pack(&sdk, &target.join(format!("apk-{}", build.name)), &contents, online.as_ref(), &apk)?;

    if options.install {
        let adb = sdk.adb();
        check(status(Command::new(&adb).args(["install", "-r"]).arg(&apk))?, "adb install")?;
        let _ = status(Command::new(&adb).args(["shell", "appops", "set", &build.app_id, "PLAY_AUDIO", "allow"]));
        let _ = status(Command::new(&adb).args(["shell", "am", "start", "-n", &format!("{}/android.app.NativeActivity", build.app_id)]));
    }
    Ok(apk)
}
