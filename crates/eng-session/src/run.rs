//! Running a program to its end with its output kept, without a console window of its own.

use std::process::{Command, Stdio};

pub struct Output {
    pub ok: bool,
    /// Standard output, then the errors.
    pub text: String,
}

impl Output {
    /// The lines that say something, the last `count` of them.
    pub fn tail(&self, count: usize) -> String {
        let lines: Vec<&str> = self.text.lines().map(str::trim_end).filter(|line| !line.trim().is_empty()).collect();
        lines[lines.len().saturating_sub(count)..].join("\n")
    }
}

pub fn run(command: &mut Command) -> Result<Output, String> {
    quiet(command);
    let name = command.get_program().to_string_lossy().into_owned();
    let done = command.stdin(Stdio::null()).output().map_err(|error| format!("cannot start {name}: {error}"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    Ok(Output { ok: done.status.success(), text: plain(&text) })
}

/// The text without the terminal's colour codes (`ESC [ ... m`).
pub fn plain(text: &str) -> String {
    let (mut clean, mut escape) = (String::with_capacity(text.len()), false);
    for character in text.chars() {
        match (escape, character) {
            (_, '\u{1b}') => escape = true,
            (true, c) if c.is_ascii_alphabetic() => escape = false,
            (true, _) => {}
            (false, c) => clean.push(c),
        }
    }
    clean
}

/// No console window flashes up for the program (Windows).
pub fn quiet(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

#[cfg(test)]
mod tests {
    #[test]
    fn colour_codes_are_dropped() {
        assert_eq!(super::plain("\u{1b}[31;1mException: \u{1b}[0mno headset"), "Exception: no headset");
    }
}
