//! A command `fauri` does not know: the program `fauri-<command>` beside this one, or on the
//! PATH, runs it with the arguments as they are. A plugin adds its commands so (`fauri ios`
//! runs `fauri-ios`); this program knows none of them.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const EXE: &str = std::env::consts::EXE_SUFFIX;

/// A command's own program: `fauri-<command>`, beside this `fauri` first.
pub fn find(command: &str) -> Option<PathBuf> {
    if command.is_empty() || !command.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let name = format!("fauri-{command}{EXE}");
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join(&name)));
    let on_path = std::env::var_os("PATH").into_iter().flat_map(|path| std::env::split_paths(&path).collect::<Vec<_>>()).map(|dir| dir.join(&name));
    beside.into_iter().chain(on_path).find(|file| file.is_file())
}

/// Runs `program` with `args`; its exit code.
pub fn run(program: &Path, args: Vec<String>) -> ExitCode {
    match Command::new(program).args(args).status() {
        Ok(done) => ExitCode::from(done.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(error) => {
            eprintln!("cannot start {}: {error}", program.display());
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_are_looked_for() {
        assert!(find("../x").is_none() && find("").is_none() && find("a b").is_none());
        assert!(find("no-such-fauri-command-here").is_none());
    }
}
