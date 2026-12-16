//! The compiler a project's code is built with (its `cargo` actions, its desktop build).
//!
//! The Rust already on the machine is used when `cargo` is on the PATH. A machine without one
//! gets the hub's own ([`install`]): a pinned Rust unpacked into the hub's folder of programs,
//! beside its Blender, and on Windows llvm-mingw for what Rust alone lacks there (the linker,
//! a C compiler, Windows' import libraries), so no Visual Studio is needed. Nothing is put
//! into the system and no rustup is involved. `FAURI_OWN_COMPILER` makes the hub's own be
//! used though the machine has a Rust.
//!
//! What the hub's own builds goes to `target/fauri-hub` in the project, apart from what a
//! developer's Rust builds, with its own Cargo home in the hub's folder.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::follow::unpack;
use crate::step::{Say, within};
use crate::toolchain::{Archive, fetch, folder};

pub const RUST_VERSION: &str = "1.99.1";

macro_rules! part {
    ($name:literal, $words:literal, $host:literal, $sha256:literal, $bytes:literal, $files:literal) => {
        Archive { file: concat!($name, "-1.99.1-", $host, ".tar.xz"), url: concat!("https://static.rust-lang.org/dist/", $name, "-1.99.1-", $host, ".tar.xz"), sha256: $sha256, name: $words, bytes: $bytes, files: $files }
    };
}

/// This system's Rust: its name there and its parts (the compiler, Cargo, the standard library).
#[cfg(all(windows, target_arch = "x86_64"))]
static RUST: Option<(&str, [Archive; 3])> = Some(("x86_64-pc-windows-gnullvm", [
    part!("rustc", "the Rust compiler", "x86_64-pc-windows-gnullvm", "00eb55f0c1fd330a0f7b82d288b32648b867bd523e55039d69c5914804dd7ad5", 89_015_764, 74),
    part!("cargo", "Cargo", "x86_64-pc-windows-gnullvm", "44753601667a1b201c9e2e4233d8311e2e7d3321273d6041a07e3d4e7966025b", 9_810_636, 68),
    part!("rust-std", "Rust's library", "x86_64-pc-windows-gnullvm", "8ddc26705e13c46530c898524b0d2657b7d416a25e8d9ffe369a97b23a619bf6", 28_986_460, 79),
]));
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
static RUST: Option<(&str, [Archive; 3])> = Some(("x86_64-unknown-linux-gnu", [
    part!("rustc", "the Rust compiler", "x86_64-unknown-linux-gnu", "2ff05ff9c08a90861e7f6e4065b40a8b87463b4576186fd613871c3e37f2091f", 84_098_960, 69),
    part!("cargo", "Cargo", "x86_64-unknown-linux-gnu", "53f3521949404d595efb06a55c12c5658d4ed1c75566f33d3d514eaebe70bd8a", 10_954_816, 68),
    part!("rust-std", "Rust's library", "x86_64-unknown-linux-gnu", "109b074225bf5b9ea3820890876bfdf4ed161adbfaf94b2b4b5984c85ee5d958", 31_563_228, 82),
]));
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
static RUST: Option<(&str, [Archive; 3])> = Some(("aarch64-apple-darwin", [
    part!("rustc", "the Rust compiler", "aarch64-apple-darwin", "23948a0a9c162fd2952defb3fb0462c44e8fcfd1a4ab8a274a1e1bdb2cf810a3", 50_728_492, 72),
    part!("cargo", "Cargo", "aarch64-apple-darwin", "685e563d94db1f003ffa5f5831439eec02569b9950b69867953c8213269c1eaf", 8_950_664, 68),
    part!("rust-std", "Rust's library", "aarch64-apple-darwin", "fe79d6ab5a0321de26463999d8c112b8ad3eafbcbcf822d66a2300b45dde1031", 30_709_240, 78),
]));
#[cfg(not(any(all(windows, target_arch = "x86_64"), all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))))]
static RUST: Option<(&str, [Archive; 3])> = None;

/// What Rust lacks on Windows without Visual Studio.
const MINGW: Archive = Archive {
    file: "llvm-mingw-20261202-ucrt-x86_64.zip",
    url: "https://github.com/mstorsjo/llvm-mingw/releases/download/20261202/llvm-mingw-20261202-ucrt-x86_64.zip",
    sha256: "89853ceeae5863c9e69b13576d0da910b586aff5b250a3a4c2951cd71b497158",
    name: "the linker and the C compiler",
    bytes: 190_692_164,
    files: 9315,
};

/// What [`install`] downloads, for the person who is asked to wait.
pub const DOWNLOAD: &str = if cfg!(windows) { "about 305 MB download, 1.4 GB on the disk" } else { "about 120 MB download, 0.7 GB on the disk" };

const EXE: &str = std::env::consts::EXE_SUFFIX;
/// Written last by [`install`]: a folder without it was not unpacked to the end.
const READY: &str = "fauri-ready";

#[derive(Debug, Clone, PartialEq)]
pub enum Compiler {
    /// The machine's own Rust: its `cargo`.
    System(PathBuf),
    /// The hub's: the folders that go first on the PATH.
    Own(Vec<PathBuf>),
}

fn rust_home() -> Result<PathBuf, String> {
    let (host, _) = RUST.as_ref().ok_or("the hub has no Rust for this system: install Rust (rustup.rs)")?;
    Ok(folder()?.join(format!("rust-{RUST_VERSION}-{host}")))
}

fn mingw_home() -> Result<PathBuf, String> {
    Ok(folder()?.join(MINGW.file.trim_end_matches(".zip")))
}

fn own() -> Option<Compiler> {
    let rust = rust_home().ok().filter(|home| home.join(READY).is_file() && home.join("bin").join(format!("cargo{EXE}")).is_file())?;
    let mut path = vec![rust.join("bin")];
    if cfg!(windows) {
        path.push(mingw_home().ok().filter(|home| home.join(READY).is_file())?.join("bin"));
    }
    Some(Compiler::Own(path))
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|folder| folder.join(format!("{name}{EXE}"))).find(|file| file.is_file())
}

/// The compiler in use: the machine's Rust, else the hub's own when it is installed.
pub fn find() -> Option<Compiler> {
    let forced = std::env::var_os("FAURI_OWN_COMPILER").is_some();
    on_path("cargo").filter(|_| !forced).map(Compiler::System).or_else(own)
}

pub const MISSING: &str = "No Rust on this machine: let the hub download its own compiler (the Setup page, or `fauri tools install compiler`), or install Rust.";

/// What the compiler in use still needs from the system, when the hub cannot bring it.
pub fn lacks() -> Option<&'static str> {
    if cfg!(windows) || on_path("cc").is_some() {
        None
    } else if cfg!(target_os = "macos") {
        Some("the Command Line Tools are missing: run `xcode-select --install`")
    } else {
        Some("a C compiler and the system's development packages are missing (Debian, Ubuntu: `sudo apt install build-essential pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libx11-dev`)")
    }
}

/// `cargo` for the project in `dir`, by the compiler in use.
pub fn cargo(dir: &Path) -> Result<Command, String> {
    match find().ok_or(MISSING)? {
        Compiler::System(cargo) => Ok(Command::new(cargo)),
        Compiler::Own(first) => {
            let mut command = Command::new(first[0].join(format!("cargo{EXE}")));
            let rest = std::env::var_os("PATH").unwrap_or_default();
            let path = std::env::join_paths(first.into_iter().chain(std::env::split_paths(&rest))).map_err(|error| error.to_string())?;
            command.env("PATH", path).env("CARGO_HOME", folder()?.join("cargo")).env("CARGO_TARGET_DIR", dir.join("target").join("fauri-hub"));
            // A build for looking at the game, not for debugging it: small and soon done.
            command.env("CARGO_INCREMENTAL", "0").env("CARGO_PROFILE_DEV_DEBUG", "false").env_remove("RUSTUP_TOOLCHAIN").env_remove("RUSTC");
            Ok(command)
        }
    }
}

/// What a program built by the compiler in use needs beside it to start on another machine.
pub fn runtime() -> Vec<PathBuf> {
    match find() {
        Some(Compiler::Own(path)) if cfg!(windows) => path.iter().map(|folder| folder.join("libunwind.dll")).filter(|file| file.is_file()).take(1).collect(),
        _ => Vec::new(),
    }
}

/// The compiler in use, as a line for the person.
pub fn line() -> String {
    match find() {
        Some(Compiler::System(cargo)) => format!("Rust on this machine: {}", cargo.display()),
        Some(Compiler::Own(path)) => format!("the hub's own Rust {RUST_VERSION}: {}", crate::game::clean(&path[0]).display()),
        None => MISSING.to_owned(),
    }
}

/// Installs the hub's own compiler, unless it is there already.
pub fn install(say: Say) -> Result<(), String> {
    let (_, parts) = RUST.as_ref().ok_or("the hub has no Rust for this system: install Rust (rustup.rs)")?;
    let (rust, mingw) = (rust_home()?, mingw_home()?);
    // <archive's name>/<part>/{bin, lib}: Rust's parts make one folder.
    let mut homes: Vec<(&Path, Vec<&Archive>, usize)> = vec![(&rust, parts.iter().collect(), 2)];
    if cfg!(windows) {
        homes.push((&mingw, vec![&MINGW], 1));
    }
    homes.retain(|(home, ..)| !home.join(READY).is_file());
    // Each archive has its share of the bar by its size: most of it to download, the rest to unpack.
    let all: u64 = homes.iter().flat_map(|(_, archives, _)| archives).map(|archive| archive.bytes).sum();
    let mut before = 0;
    for (home, archives, strip) in homes {
        let _ = std::fs::remove_dir_all(home);
        for archive in archives {
            let at = |part: f32| (before as f32 + archive.bytes as f32 * part) / all as f32;
            let file = fetch(archive, &mut within(say, at(0.0), at(0.6)))?;
            unpack(&file, home, strip, archive.files, archive.name, &mut within(say, at(0.6), at(1.0)))?;
            // The download is not needed again.
            let _ = std::fs::remove_file(file);
            before += archive.bytes;
        }
        std::fs::write(home.join(READY), RUST_VERSION).map_err(|error| error.to_string())?;
    }
    own().map(|_| ()).ok_or_else(|| "the compiler was unpacked, but its cargo is not where it should be".to_owned())
}
