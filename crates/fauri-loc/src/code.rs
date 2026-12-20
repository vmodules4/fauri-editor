//! Keys the game's Rust code uses: `loc!("key", name = …)` and `Loc::new("key")`, the game's
//! own functions (`add_function("NOTE", …)`), and the `loc-used:` marker for keys built at
//! run time.

use std::path::{Path, PathBuf};

/// Where code or a scene uses a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    pub key: String,
    /// The value names given with it (`loc!("left", n = 3)` gives `n`).
    pub values: Vec<String>,
    /// As findings show it: from the project folder.
    pub file: String,
    pub line: usize,
}

/// What the code says about texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Code {
    pub uses: Vec<Use>,
    /// `loc!(name)`: a key built at run time, which no tool can see (file, line).
    pub dynamic: Vec<(String, usize)>,
    /// Keys or prefixes (`level-*`) a `loc-used:` comment names.
    pub used: Vec<String>,
    /// Functions the game adds to messages.
    pub functions: Vec<String>,
    /// Value names code gives later or to every message: `.set("n", …)`, `.with("n", …)`,
    /// `set_global("n", …)`. Not tied to a key: reading that would need the compiler.
    pub set: Vec<String>,
}

/// Values every message sees without code passing them (`Locale` sets them).
pub const GLOBALS: [&str; 2] = ["platform", "input"];

/// The marker for keys a tool cannot see: `// loc-used: level-* boss-intro` in code, a scene
/// or a table's comment.
pub const MARKER: &str = "loc-used:";

impl Code {
    /// Whether `key` is used somewhere or named by a marker.
    pub fn uses_key(&self, key: &str) -> bool {
        let base = key.split_once('.').map_or(key, |(base, _)| base);
        self.uses.iter().any(|found| found.key == key || found.key.split_once('.').is_some_and(|(found, _)| found == base) || found.key == base)
            || self.used.iter().any(|pattern| match pattern.strip_suffix('*') {
                Some(prefix) => key.starts_with(prefix),
                None => pattern == key || pattern == base,
            })
    }

    /// Reads the marker from any text: a comment of code, scene or table.
    pub fn markers(&mut self, text: &str) {
        for line in text.lines() {
            if let Some((_, rest)) = line.split_once(MARKER) {
                self.used.extend(rest.split([' ', ',', '\t']).filter(|word| !word.is_empty()).map(str::to_owned));
            }
        }
    }

    /// Scans one Rust file.
    pub fn scan_rust(&mut self, file: &str, text: &str) {
        self.markers(text);
        for (index, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            let rest_of_file = &text[offset(text, index)..];
            let own = |at: usize| !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
            for (at, _) in line.match_indices("loc!(").filter(|(at, _)| own(*at)) {
                let call = &rest_of_file[at + 5..];
                match literal(call) {
                    Some((key, after)) => self.uses.push(Use { key, values: values(after), file: file.to_owned(), line: index + 1 }),
                    None => self.dynamic.push((file.to_owned(), index + 1)),
                }
            }
            for (at, _) in line.match_indices("Loc::new(") {
                if let Some((key, _)) = literal(&rest_of_file[at + 9..]) {
                    self.uses.push(Use { key, values: Vec::new(), file: file.to_owned(), line: index + 1 });
                }
            }
            for (at, _) in line.match_indices("add_function(") {
                if let Some((name, _)) = literal(&rest_of_file[at + 13..]) {
                    self.functions.push(name);
                }
            }
            for call in [".set(", ".with(", "set_global("] {
                for (at, _) in line.match_indices(call) {
                    if let Some((name, _)) = literal(&rest_of_file[at + call.len()..]).filter(|(name, _)| !self.set.contains(name)) {
                        self.set.push(name);
                    }
                }
            }
        }
    }
}

fn offset(text: &str, line: usize) -> usize {
    text.split_inclusive('\n').take(line).map(str::len).sum()
}

/// A string literal at the start (after spaces) and the text after it.
fn literal(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let body = text.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = body.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((out, &body[at + 1..])),
            '\\' => out.extend(chars.next().map(|(_, c)| c)),
            '\n' => return None,
            c => out.push(c),
        }
    }
    None
}

/// `, n = 3, who = loc!("x"))` -> `["n", "who"]`: names at the top level of the call.
fn values(text: &str) -> Vec<String> {
    let (mut depth, mut names, mut part, mut in_string) = (0i32, Vec::new(), String::new(), false);
    let push = |part: &str, names: &mut Vec<String>| {
        if let Some((name, _)) = part.split_once('=') {
            let name = name.trim();
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                names.push(name.to_owned());
            }
        }
    };
    let mut previous = ' ';
    for c in text.chars() {
        match c {
            '"' if previous != '\\' => in_string = !in_string,
            _ if in_string => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                push(&part, &mut names);
                part.clear();
                previous = c;
                continue;
            }
            _ => {}
        }
        if depth == 0 && !in_string {
            part.push(c);
        }
        previous = c;
    }
    push(&part, &mut names);
    names
}

/// The `.rs` files below `root`, without `target`, `vendor`, hidden folders and `skip`.
pub fn rust_files(root: &Path, skip: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(root, skip, "rs", &mut out);
    out.sort();
    out
}

/// Files with `extension` below `dir`, without `target`, `vendor`, hidden folders and `skip`.
pub(crate) fn walk(dir: &Path, skip: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || path == skip {
            continue;
        }
        if path.is_dir() {
            if name != "target" && name != "vendor" && name != "node_modules" {
                walk(&path, skip, extension, out);
            }
        } else if path.extension().is_some_and(|found| found == extension) {
            out.push(path);
        }
    }
}
