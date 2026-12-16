//! The repository's own build steps, run by Cargo (`cargo hub ...`, an alias of
//! `cargo run -p fauri-build --` in `.cargo/config.toml`): nothing but Rust is needed, on any
//! system.
//!
//!   cargo hub [--out dist/Hub] [--debug] [--together]     the hub's folder (`hub`)
//!   cargo hub pieces --folder <hub's folder> --system <name> --out <folder> [--dev <mark>]
//!                                                         its update pieces and their list (`pieces`)
//!   cargo hub addon [--zip <file>] [--blender <blender>]  the add-on packed, installed (`addon`)
//!   cargo hub version [--tag <tag>]                       the version; fails when the tag is another

mod addon;
mod hub;
mod pack;
mod pieces;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The editor's folder: this package lies in `tools/build` of it.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().map(|path| PathBuf::from(path.to_string_lossy().trim_start_matches(r"\\?\"))).expect("the editor's folder")
}

/// The version being made: the `VERSION` file, as a release's tag is spelled (`v0.3.7`).
fn version() -> Result<String, String> {
    let file = root().join("VERSION");
    let text = std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(format!("v{}", text.trim()))
}

struct Args(Vec<String>);

impl Args {
    fn flag(&self, name: &str) -> bool {
        self.0.iter().any(|arg| arg == name)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.0.iter().position(|arg| arg == name).and_then(|at| self.0.get(at + 1)).map(String::as_str)
    }

    fn need(&self, name: &str) -> Result<&str, String> {
        self.value(name).ok_or_else(|| format!("{name} <value> is needed"))
    }
}

fn run() -> Result<(), String> {
    let args = Args(std::env::args().skip(1).collect());
    match args.0.first().map(String::as_str) {
        Some("pieces") => pieces::make(Path::new(args.need("--folder")?), args.need("--system")?, Path::new(args.need("--out")?), args.value("--dev")),
        Some("addon") => {
            let zip = args.value("--zip").map_or_else(|| std::env::temp_dir().join("engine_export.zip"), PathBuf::from);
            addon::pack(&zip)?;
            println!("packed {}", zip.display());
            args.value("--blender").map_or(Ok(()), |blender| addon::install(Path::new(blender), &zip))
        }
        Some("version") => {
            let version = version()?;
            match args.value("--tag") {
                Some(tag) if tag != version => Err(format!("the tag is {tag}, the VERSION file says {version}: change the file first")),
                _ => Ok(println!("{version}")),
            }
        }
        Some(other) if !other.starts_with("--") => Err(format!("cargo hub [pieces | addon | version]: not {other}")),
        _ => hub::build(&args.value("--out").map_or_else(|| root().join("dist/Hub"), PathBuf::from), args.flag("--debug"), args.flag("--together")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
