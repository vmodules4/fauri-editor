//! A project's Android builds (`project.ron`, `android`): what `fauri android` builds, installs,
//! sends assets to and measures.
//!
//! ```ron
//! android: [
//!     (
//!         name: "quest",
//!         // The Cargo workspace of the build and its package with the application library.
//!         workspace: "xr/Cargo.toml",
//!         package: "my-game-xr",
//!         app_id: "com.example.quest",
//!         manifest: "android/AndroidManifest.xml",
//!         // Made in the project's `dist/`; `{abi}` is replaced.
//!         apk: "MyGame-quest.apk",
//!         // The system property the application reads its debug flags from.
//!         flags_property: Some("debug.mygame.flags"),
//!         bench_flags: "bot,freeze=6,stages=default",
//!         // Online play when the project has its provider's files, with these permissions.
//!         online: true,
//!         online_permissions: ["android.permission.RECORD_AUDIO"],
//!     ),
//! ],
//! ```

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AndroidBuild {
    pub name: String,
    pub workspace: String,
    pub package: String,
    pub app_id: String,
    pub manifest: String,
    pub apk: String,
    /// `arm64-v8a` (a headset, a phone) or `x86_64` (an emulator).
    #[serde(default = "default_abi")]
    pub abi: String,
    #[serde(default = "default_api_level")]
    pub api_level: u32,
    /// The debug signing key, made on first use; relative to the project.
    #[serde(default = "default_keystore")]
    pub keystore: String,
    #[serde(default)]
    pub flags_property: Option<String>,
    /// The flags of `fauri android bench` when none are given.
    #[serde(default)]
    pub bench_flags: String,
    /// The APK carries online play when the project has the files a linked crate asks for
    /// (`[package.metadata.fauri.android-files]` in that crate's manifest).
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub online_permissions: Vec<String>,
}

impl AndroidBuild {
    /// The application library's name: the package's, with `_` for `-`.
    pub fn library(&self) -> String {
        self.package.replace('-', "_")
    }

    pub fn apk_name(&self, abi: &str) -> String {
        self.apk.replace("{abi}", abi)
    }
}

fn default_abi() -> String {
    "arm64-v8a".into()
}

fn default_api_level() -> u32 {
    29
}

fn default_keystore() -> String {
    "android/debug.keystore".into()
}
