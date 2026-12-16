//! Programs that say how far they are while they run: Cargo and Git write a progress line over
//! the one before with a carriage return, `tar` lists the files it unpacks. Their output is
//! read as it comes and said as steps; what is no progress is kept, as [`crate::run`] does.

use std::io::{BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Sender, channel};

use crate::run::{Output, plain, quiet, run};
use crate::step::{Say, Step};
use crate::toolchain::system;

/// The lines of `from`, ended by a line feed or a carriage return, as they come.
fn lines(from: impl Read, errors: bool, send: &Sender<(bool, String)>) {
    let mut line = Vec::new();
    for byte in BufReader::new(from).bytes().map_while(Result::ok).chain([b'\n']) {
        if byte != b'\n' && byte != b'\r' {
            line.push(byte);
        } else if !line.is_empty() {
            let _ = send.send((errors, plain(&String::from_utf8_lossy(&line)).trim_end().to_owned()));
            line.clear();
        }
    }
}

/// Runs `command` to its end. `read` gets each line of its output: the step it means, or none
/// for one that is to be kept.
pub(crate) fn follow(command: &mut Command, say: Say, read: &mut dyn FnMut(&str) -> Option<Step>) -> Result<Output, String> {
    quiet(command);
    let name = command.get_program().to_string_lossy().into_owned();
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|error| format!("cannot start {name}: {error}"))?;
    let (send, heard) = channel();
    if let (Some(out), Some(errors)) = (child.stdout.take(), child.stderr.take()) {
        let other = send.clone();
        std::thread::spawn(move || lines(out, false, &other));
        std::thread::spawn(move || lines(errors, true, &send));
    }
    let (mut out, mut errors, mut last) = (String::new(), String::new(), None);
    for (error, line) in heard {
        match read(&line) {
            Some(step) => {
                if last.as_ref() != Some(&step) {
                    say(step.clone());
                    last = Some(step);
                }
            }
            None => {
                let kept = if error { &mut errors } else { &mut out };
                kept.push_str(&line);
                kept.push('\n');
            }
        }
    }
    let ok = child.wait().map_err(|error| error.to_string())?.success();
    Ok(Output { ok, text: out + &errors })
}

/// Of a progress line `Building [===>  ] 12/430: bevy_ecs, foo(build)`: 12, 430, the names.
fn counted(line: &str) -> Option<(u32, u32, &str)> {
    let (count, names) = line.trim_start().strip_prefix("Building [")?.split_once("] ")?.1.split_once(':').unwrap_or_default();
    let (done, of) = count.trim().split_once('/')?;
    Some((done.parse().ok()?, of.parse().ok()?, names.trim()))
}

/// The share of a build's bar its crates have; the rest is the last one's, the program itself:
/// optimised as a whole and linked.
const CRATES: f32 = 0.9;

/// How far a build is in time when `done` of its crates are. The small ones come first, the
/// big ones (the engine's) wait for them: measured on a whole build of a new game, half the
/// crates are there after 8% of the time and nine tenths after a third.
fn in_time(done: f32) -> f32 {
    CRATES * done.powi(4)
}

/// Reads Cargo's lines; what was built before (`fresh`: the count the build began with) is no
/// part of the way.
#[derive(Default)]
struct Build {
    fresh: Option<u32>,
}

impl Build {
    /// What a line says of the build; none for one that says nothing of it.
    fn step(&mut self, line: &str) -> Option<Step> {
        if let Some((done, of, names)) = counted(line) {
            let fresh = *self.fresh.get_or_insert(done);
            let part = in_time((done - fresh.min(done)) as f32 / (of - fresh.min(of)).max(1) as f32);
            if done + 1 < of {
                return Some(Step::new(format!("Compiling {done} of {of}: {names}"), part));
            }
            let text = format!("Putting the program together: {}", names.split([',', '(']).next().unwrap_or_default().trim());
            // All there was to build: nobody knows how long it takes.
            return Some(if fresh + 1 >= of { Step::unknown(text) } else { Step::new(text, part) });
        }
        let line = line.trim();
        let word = line.split(' ').next().unwrap_or_default();
        ["Updating", "Downloading", "Downloaded", "Locking", "Blocking"].contains(&word).then(|| Step::unknown(line))
    }
}

/// Makes `cargo` say how far it is though nobody sees its terminal.
fn speak(cargo: &mut Command) {
    cargo.env("CARGO_TERM_PROGRESS_WHEN", "always").env("CARGO_TERM_PROGRESS_WIDTH", "140").env("CARGO_TERM_COLOR", "never");
}

/// Runs a Cargo command, its build said as steps. What `cargo run` starts is a step of its own.
pub fn cargo(command: &mut Command, say: Say) -> Result<Output, String> {
    speak(command);
    let mut build = Build::default();
    // A crate's own line ("Compiling foo v1.0") is said by the count already.
    let mut read = |line: &str| {
        let running = line.trim_start().strip_prefix("Running `").map(|_| Step::unknown("running"));
        running.or_else(|| build.step(line))
    };
    follow(command, say, &mut read)
}

/// Runs any program; `cargo` says how far it is, and so does `fauri`, whose builds are Cargo's
/// (it hands its output and its environment on).
pub(crate) fn any(program: &str, command: &mut Command, say: Say) -> Result<Output, String> {
    if ["cargo", "fauri"].contains(&program) { cargo(command, say) } else { run(command) }
}

/// Unpacks `archive` of `files` files into `to`, without the first `strip` folders of its
/// paths; `name`: what it is, for the person.
pub(crate) fn unpack(archive: &Path, to: &Path, strip: usize, files: u32, name: &str, say: Say) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|error| error.to_string())?;
    let mut count = 0;
    let text = format!("Unpacking {name}");
    say(Step::new(text.clone(), 0.0));
    let mut tar = Command::new(system("tar"));
    tar.arg("-xvf").arg(archive).arg("-C").arg(to);
    if strip > 0 {
        tar.arg(format!("--strip-components={strip}"));
    }
    let done = follow(&mut tar, say, &mut |line| {
        // `x path` (Windows, macOS) or the path alone (Linux); an error names the program.
        if line.starts_with("tar") {
            return None;
        }
        count += 1;
        Some(Step::new(text.clone(), (count * 100 / files.max(1)) as f32 / 100.0))
    })?;
    if done.ok { Ok(()) } else { Err(format!("unpacking {} failed:\n{}", archive.display(), done.tail(4))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_says_how_far_it_is() {
        let mut build = Build::default();
        assert_eq!(build.step("    Building [      ] 0/400: libc(build.rs)").unwrap().part, Some(0.0));
        let half = build.step("    Building [=====>      ] 200/400: bevy_ecs, foo(build.rs)").unwrap();
        assert_eq!(half.text, "Compiling 200 of 400: bevy_ecs, foo(build.rs)");
        assert!(half.part.unwrap() < 0.1);
        let last = build.step("    Building [=====>] 399/400: my-game(bin)").unwrap();
        assert_eq!(last.text, "Putting the program together: my-game");
        assert!(last.part.unwrap() > 0.85);
        assert_eq!(build.step("    Updating crates.io index").unwrap().part, None);
        assert_eq!((build.step("error[E0425]: cannot find value"), build.step("   Compiling foo v1.0")), (None, None));
    }

    #[test]
    fn a_build_of_the_program_alone_has_no_length() {
        assert_eq!(Build::default().step("    Building [=====>] 399/400: my-game(bin)").unwrap().part, None);
    }

    #[test]
    fn a_line_ends_with_either_return() {
        let (send, heard) = channel();
        lines("one\rtwo\r\nthree".as_bytes(), true, &send);
        drop(send);
        assert_eq!(heard.iter().map(|(_, line)| line).collect::<Vec<_>>(), ["one", "two", "three"]);
    }
}
