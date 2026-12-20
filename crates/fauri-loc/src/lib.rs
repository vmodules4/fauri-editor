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
//! * [`export`], [`import`], [`pull`]: tables for translators (CSV, XLIFF 1.2; [`sheet`] is
//!   the table in memory) and the way back; [`convert`]: older formats (flat JSON, `key<TAB>text`)
//!   as a `.ftl` table, once.
//! * [`ron_edit`]: `locales.ron` changed in its text, comments and layout kept.
//! * [`KeyIndex`]: the keys of the tables for a picker (search, state per language);
//!   [`add_key`]: a new key in the source language. [`scene_edit`]: a key set in a scene's
//!   text; [`bsn_text`]: a scene's entities as text, and the `// loc-raw` marker of labels that
//!   keep their own text on purpose.
//!
//! * [`app_names`]: the application's name per language (`app-name`), for the Android build;
//!   [`ios`]: the same as `InfoPlist.strings` files.
//!
//! Keys built at run time: a comment `loc-used: level-* boss-intro` in code, a scene or a
//! table says they are used. Fonts built into the game's code: `built_in` in `locales.ron`.

#![forbid(unsafe_code)]

mod add;
mod android_manifest;
pub mod app_name;
mod assemble;
mod bsn_lex;
pub mod bsn_text;
mod check;
mod convert;
pub mod csv;
pub mod code;
mod disk;
mod dry_run;
mod export;
mod extract;
mod import;
mod json;
pub mod keys;
pub mod fonts;
pub mod ios;
mod letters;
mod letters_report;
mod mark;
mod pack;
mod project;
mod pull;
pub mod rows;
mod save;
pub mod ron_edit;
mod ron_tokens;
pub mod scene_edit;
pub mod scenes;
pub mod sheet;
mod sheet_build;
pub mod state;
mod stats;
pub mod tables;
pub mod usage;
pub mod xliff;

pub use add::{FIRST_TABLE, add, init};
pub use app_name::{APP_NAME, AppName, AppNames, app_names};
pub use check::{Report, check};
pub use disk::Disk;
pub use dry_run::extract_dry;
pub use export::{Format, export};
pub use extract::{Extracted, extract};
pub use convert::{Converted, convert};
pub use import::{ImportOptions, Imported, import, import_sheet};
pub use keys::{KeyEntry, KeyIndex, KeyState, add_key};
pub use pack::stage_lang_pack;
pub use fauri_locale::Lang;
pub use fauri_locale::tools::{Finding, Severity};
pub use letters_report::{LangLetters, RoleLetters, letters};
pub use mark::{mark, refresh};
pub use pull::{LIMIT, download, pull};
pub use project::{LOCALES, Locales, write};
pub use stats::{LangStats, stats};
pub use sheet_build::sheet;
pub use rows::{Row, RowState, rows};
pub use save::{entry_text, save_entry};
