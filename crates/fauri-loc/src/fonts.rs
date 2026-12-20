//! Which letters the fonts of a language draw. A role's chain is the engine's (`fauri-ui-core`):
//! its `locales.ron` fonts limited to the language, its fonts built into code (`built_in`),
//! its other `locales.ron` fonts, then the chain of `body`, then the engine's Noto Sans (Bold for
//! `title`, else Regular) unless the game turns off `fauri-ui-core`'s default features.

use std::collections::BTreeMap;
use std::path::PathBuf;

use fauri_locale::{Lang, Manifest};

use crate::Locales;

/// The role every other role falls back to.
pub const BODY: &str = "body";

/// The engine's last font of every chain (`fauri-ui-core`, feature `default-font`), by these names.
pub const NOTO_REGULAR: &str = "(engine) Noto Sans Regular";
pub const NOTO_BOLD: &str = "(engine) Noto Sans Bold";

/// Whether the game keeps the engine's default font: no `Cargo.toml` of the project (its root
/// or `crates/*`) names `fauri-ui-core` with `default-features = false`.
pub fn engine_font(locales: &Locales) -> bool {
    let crates = std::fs::read_dir(locales.root.join("crates")).into_iter().flatten().flatten().map(|entry| entry.path().join("Cargo.toml"));
    let files = std::iter::once(locales.root.join("Cargo.toml")).chain(crates);
    !files.filter_map(|file| std::fs::read_to_string(file).ok()).any(|text| text.lines().any(|line| line.contains("fauri-ui-core") && line.replace(' ', "").contains("default-features=false")))
}

/// The font files of a project, read once.
#[derive(Default)]
pub struct Fonts {
    /// Path under `assets/` -> the file's bytes, or why it could not be read.
    files: BTreeMap<String, Result<Vec<u8>, String>>,
}

impl Fonts {
    /// Reads every font `locales.ron` names.
    pub fn load(locales: &Locales, manifest: &Manifest) -> Self {
        let mut fonts = Self::default();
        let named = manifest.fonts.values().flatten().map(|font| font.file.clone()).chain(manifest.built_in.values().flatten().cloned());
        for file in named {
            let path: PathBuf = locales.assets.join(&file);
            let bytes = std::fs::read(&path).map_err(|_| format!("{} not found", locales.show(&path))).and_then(|bytes| match ttf_parser::Face::parse(&bytes, 0) {
                Ok(_) => Ok(bytes),
                Err(error) => Err(format!("{} is not a font: {error}", locales.show(&path))),
            });
            fonts.files.insert(file, bytes);
        }
        if engine_font(locales) {
            fonts.files.insert(NOTO_REGULAR.to_owned(), Ok(fauri_fonts::NOTO_SANS_REGULAR.to_vec()));
            fonts.files.insert(NOTO_BOLD.to_owned(), Ok(fauri_fonts::NOTO_SANS_BOLD.to_vec()));
        }
        fonts
    }

    /// Fonts that could not be read, and why.
    pub fn broken(&self) -> Vec<String> {
        self.files.values().filter_map(|file| file.as_ref().err().cloned()).collect()
    }

    /// [`chain`], then the engine's Noto Sans when the game keeps it (Bold for `title`).
    pub fn chain(&self, manifest: &Manifest, role: &str, lang: &Lang) -> Vec<String> {
        let mut files = chain(manifest, role, lang);
        let engine = if role == "title" { NOTO_BOLD } else { NOTO_REGULAR };
        if self.files.contains_key(engine) {
            files.push(engine.to_owned());
        }
        files
    }

    /// Whether the font file has the letter.
    pub fn has(&self, file: &str, letter: char) -> bool {
        let Some(Ok(bytes)) = self.files.get(file) else { return false };
        ttf_parser::Face::parse(bytes, 0).is_ok_and(|face| face.glyph_index(letter).is_some_and(|id| id.0 != 0))
    }
}

/// The roles a project names: `body` and those of `fonts` and `built_in`.
pub fn roles(manifest: &Manifest) -> Vec<String> {
    let mut roles: Vec<String> = std::iter::once(BODY.to_owned()).chain(manifest.fonts.keys().cloned()).chain(manifest.built_in.keys().cloned()).collect();
    roles.sort();
    roles.dedup();
    roles
}

/// The font files a letter of `role` is looked for in when `lang` is shown, in order.
pub fn chain(manifest: &Manifest, role: &str, lang: &Lang) -> Vec<String> {
    let langs = lang.fallbacks();
    let one = |role: &str| {
        let listed = manifest.fonts.get(role).cloned().unwrap_or_default();
        let limited = listed.iter().filter(|font| font.only.iter().any(|only| langs.contains(only))).map(|font| font.file.clone());
        let built_in = manifest.built_in.get(role).cloned().unwrap_or_default();
        let general = listed.iter().filter(|font| font.only.is_empty()).map(|font| font.file.clone());
        limited.chain(built_in).chain(general).collect::<Vec<_>>()
    };
    let mut files = one(role);
    if role != BODY {
        files.extend(one(BODY));
    }
    // A file twice in the chain adds no letters.
    let mut seen = Vec::new();
    files.retain(|file| !seen.contains(file) && {
        seen.push(file.clone());
        true
    });
    files
}

/// Characters that are never drawn as letters: spaces (a missing one is drawn as a plain
/// space) and invisible marks.
pub fn needs_no_glyph(c: char) -> bool {
    c.is_whitespace() || c.is_control() || matches!(c, '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFFC}')
}

/// The letters of `text` no font of the chain draws, sorted, each once.
pub fn missing(fonts: &Fonts, chain: &[String], text: &str) -> Vec<char> {
    let mut letters: Vec<char> = text.chars().filter(|c| !needs_no_glyph(*c)).collect();
    letters.sort_unstable();
    letters.dedup();
    letters.into_iter().filter(|c| !chain.iter().any(|file| fonts.has(file, *c))).collect()
}

/// The letters `text` has only in capitals by the language's rules (`ß` → `SS` has none new,
/// Turkish `i` → `İ` has one).
pub fn capitals_only(lang: &Lang, text: &str) -> String {
    lang.to_upper(text).chars().filter(|c| !text.contains(*c)).collect()
}

/// `'Ж' (U+0416)`, as lists of letters print them.
pub fn shown(letters: &[char]) -> String {
    letters.iter().map(|c| format!("'{c}' (U+{:04X})", *c as u32)).collect::<Vec<_>>().join(", ")
}
