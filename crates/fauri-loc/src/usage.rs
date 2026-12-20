//! What the project's code, scenes and tables say about keys, gathered once.

use crate::code::{Code, rust_files, walk};
use crate::scenes::{self, Scene};
use crate::tables::Texts;
use crate::Locales;

/// The keys code and scenes use, markers included.
#[derive(Clone, Debug, Default)]
pub struct Usage {
    pub code: Code,
    pub scenes: Scene,
}

impl Usage {
    /// Reads the Rust files below the project folder (not the assets), the `.bsn` files of
    /// the assets, and the `loc-used:` markers of the tables.
    pub fn scan(locales: &Locales, texts: Option<&Texts>) -> Self {
        let mut usage = Self::default();
        for file in rust_files(&locales.root, &locales.assets) {
            if let Ok(text) = std::fs::read_to_string(&file) {
                usage.code.scan_rust(&locales.show(&file), &text);
            }
        }
        let mut scene_files = Vec::new();
        walk(&locales.assets, &locales.dir, "bsn", &mut scene_files);
        scene_files.sort();
        for file in scene_files {
            if let Ok(text) = std::fs::read_to_string(&file) {
                usage.code.markers(&text);
                let found = scenes::scan(&locales.show(&file), &text);
                usage.scenes.uses.extend(found.uses);
                usage.scenes.unkeyed.extend(found.unkeyed);
                usage.scenes.roles.extend(found.roles);
            }
        }
        for table in texts.map(|texts| texts.tables.as_slice()).unwrap_or_default() {
            usage.code.markers(&table.text);
        }
        usage
    }

    /// Every use, code first.
    pub fn uses(&self) -> impl Iterator<Item = &crate::code::Use> {
        self.code.uses.iter().chain(&self.scenes.uses)
    }

    pub fn uses_key(&self, key: &str) -> bool {
        self.code.uses_key(key) || self.scenes.uses.iter().any(|found| found.key == key || found.key.split_once('.').is_some_and(|(base, _)| base == key))
    }

    /// The font role a key is drawn with, when a scene says.
    pub fn role(&self, key: &str) -> Option<&str> {
        self.scenes.roles.iter().find(|(found, _)| found == key).map(|(_, role)| role.as_str())
    }
}
