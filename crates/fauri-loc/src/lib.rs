//! The translated texts of a game project on disk: what `fauri loc`, `fauri check`, the
//! session and the hub share. Everything that knows the Fluent format is in the engine's
//! `fauri-locale` (feature `tools`); this crate knows folders, files and the project.
//!
//! ```no_run
//! use fauri_loc::Locales;
//!
//! let locales = Locales::find(std::path::Path::new("my-game")).unwrap();
//! let report = fauri_loc::check(&locales);
//! for finding in &report.findings {
//!     println!("{finding}"); // assets/locales/ru/ui.ftl:12: error: …
//! }
//! assert_eq!(report.errors(), 0);
//! ```
//!
//! * [`Locales`]: where the project's texts are (`project.ron`'s assets, `locales/`).
//! * [`check`]: every check, read-only, as [`Finding`]s (errors fail `fauri check`; warnings are
//!   work left). [`stats`]: progress per language. [`letters`]: letters per language and
//!   role, and which the fonts lack.
//! * [`extract`]: keys of code (`loc!`) and scenes (`Localized`) added to the source language,
//!   unused ones listed, `locales.ron`'s lists set to the files. [`init`], [`add`]: a first
//!   or another language. [`refresh`], [`mark`]: the state files (`locales/<lang>/.state.ron`).
//! * [`ron_edit`]: `locales.ron` changed in its text, comments and layout kept.
//!
//! Keys built at run time: a comment `loc-used: level-* boss-intro` in code, a scene or a
//! table says they are used. Fonts built into the game's code: `built_in` in `locales.ron`.

#![forbid(unsafe_code)]

mod add;
mod check;
pub mod code;
mod disk;
mod extract;
pub mod fonts;
mod letters;
mod letters_report;
mod mark;
mod project;
pub mod ron_edit;
mod ron_tokens;
pub mod scenes;
pub mod state;
mod stats;
pub mod tables;
pub mod usage;

pub use add::{FIRST_TABLE, add, init};
pub use check::{Report, check};
pub use disk::Disk;
pub use extract::{Extracted, extract};
pub use fauri_locale::Lang;
pub use fauri_locale::tools::{Finding, Severity};
pub use letters_report::{LangLetters, RoleLetters, letters};
pub use mark::{mark, refresh};
pub use project::{LOCALES, Locales, write};
pub use stats::{LangStats, stats};
