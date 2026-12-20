//! The Texts section of a project's page: the game's keys in one of its languages with their
//! state (translated, missing, stale, same as source), a search, a filter of open work, the
//! numbers of `fauri loc stats`, and one entry edited and saved (`fauri_loc::save_entry`:
//! checked first, comments kept, the state updated). The hub knows no game: everything comes
//! from the project's `assets/locales`. A running game re-reads a changed table by itself.
//!
//! The page is built by `frame`; this section's body is added to it once it is there (`view`),
//! from the resource [`Texts`] kept here.

mod act;
pub mod labels;
mod view;

use std::path::PathBuf;

use bevy::prelude::*;
use fauri_loc::{Lang, LangStats, Locales, Row};

use crate::{Hub, Page, Section};

/// What the section shows, for the project it was loaded for.
#[derive(Resource, Default)]
pub struct Texts {
    dir: Option<PathBuf>,
    locales: Option<Locales>,
    /// The game's languages: id and name; none without `locales.ron`.
    langs: Vec<(Lang, String)>,
    lang: Option<Lang>,
    rows: Vec<Row>,
    stats: Option<LangStats>,
    /// Why the texts could not be read.
    error: Option<String>,
    only_open: bool,
    editing: Option<Editing>,
    /// Text to type into the edit field once it is on the page, and frames to wait for it.
    prefill: Option<(String, u8)>,
}

/// The entry being edited.
pub struct Editing {
    key: String,
    /// The source language's entry, as written.
    source: String,
    /// The entry in the language now, as written, if it has one.
    now: Option<String>,
    /// Why the last save was refused.
    errors: Vec<String>,
}

/// What the section's buttons do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// That language of the game.
    Lang(usize),
    OnlyOpen,
    /// That row (of [`Texts`]'s rows) edited.
    Edit(usize),
    Save,
    Cancel,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Texts>()
        .add_systems(Update, (act::press, act::typed, load).chain().after(crate::start::waited).before(crate::frame::build))
        .add_systems(Update, (view::fill, act::prefill).after(crate::frame::build));
}

impl Texts {
    /// Rows and numbers read again for the language chosen.
    fn reload(&mut self) {
        let Some(locales) = &self.locales else { return };
        let Some(lang) = self.lang.clone() else { return };
        match (fauri_loc::rows(locales, &lang), fauri_loc::stats(locales)) {
            (Ok(rows), Ok(stats)) => (self.rows, self.stats, self.error) = (rows, stats.into_iter().find(|row| row.lang == lang), None),
            (Err(error), _) | (_, Err(error)) => (self.rows, self.stats, self.error) = (Vec::new(), None, Some(error)),
        }
    }

    /// The project at `dir` read: its languages (the first translation chosen) and rows.
    fn open(&mut self, dir: &std::path::Path) {
        *self = Self { dir: Some(dir.to_path_buf()), only_open: self.only_open, ..default() };
        let locales = match Locales::find(dir) {
            Ok(locales) => locales,
            Err(error) => return self.error = Some(error),
        };
        if let Ok((_, manifest)) = locales.manifest() {
            self.langs = manifest.languages.iter().map(|entry| (entry.id.clone(), entry.name.clone())).collect();
            self.lang = manifest.languages.iter().map(|entry| entry.id.clone()).find(|lang| *lang != manifest.source).or(Some(manifest.source.clone()));
        }
        self.locales = Some(locales);
        self.reload();
    }
}

/// The opened project's texts read when the section is shown for it.
fn load(mut texts: ResMut<Texts>, mut hub: ResMut<Hub>) {
    let Page::Project(index) = hub.page else { return };
    if hub.section != Section::Texts {
        return;
    }
    let Some(dir) = hub.entries.get(index).map(|entry| entry.dir.clone()) else { return };
    if texts.dir.as_deref() != Some(dir.as_path()) {
        texts.open(&dir);
        hub.dirty = true;
    }
}
