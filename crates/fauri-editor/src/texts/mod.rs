//! The game's texts in the editor. A game with `assets/locales/locales.ron` gets the engine's
//! `LocalePlugin` and `Ui3dPlugin`, so a `Label3d` next to a `Localized` draws as in the game:
//! the text of its key in the language shown, its fit, case and chain of fonts (the fonts
//! `locales.ron` names, the built-in ones read from its `built_in`). An `.ftl` changed on disk
//! shows at once.
//!
//! * the toolbar's language choice (`langs`): the game's languages and `qps-ploc`, `qps-keys`;
//!   it starts in the source language (or `--lang`) and is never saved - not into the scene,
//!   not into the game's files;
//! * the Inspector's key field (`view`, `picker`): the key of the selected label, its text in
//!   the language shown or what is wrong with it, a picker that searches the keys of every
//!   table, and a new key added to the source language from there;
//! * a key picked is kept (`write`): a scene written by hand gets it in its text; a scene made
//!   in Blender gets it through Blender (the session), where the next save exports it.
//!
//! The types (`Label3d`, `Localized`) are registered in every project, so Blender's list of
//! components has them; a game without texts draws no labels here, as before.

mod langs;
mod picker;
mod view;
mod write;

use std::path::Path;

use bevy::prelude::*;
use fauri_loc::{KeyIndex, Locales};
use fauri_locale_core::{Lang, LocalePlugin, Localized, TextsReloaded};
use fauri_ui_core::{Fit, Label3d, TextAlign, TextCase, Ui3dPlugin, UiFontsApp};

pub(crate) use picker::build as key_field;
pub(crate) use view::{KeyView, key_view};

/// The game's tables as the picker searches them; none when the game has no texts.
#[derive(Resource)]
pub(crate) struct GameTexts {
    pub locales: Locales,
    pub index: KeyIndex,
    /// Why the tables cannot be read, if they cannot.
    pub error: Option<String>,
}

/// The game's own body font for the Inspector's lines of game text: the panels' font has Latin
/// letters only.
#[derive(Resource, Default, Clone)]
pub(crate) struct PreviewFont(pub Option<Handle<bevy::text::Font>>);

impl GameTexts {
    fn reload(&mut self) {
        match KeyIndex::load(&self.locales) {
            Ok(index) => (self.index, self.error) = (index, None),
            Err(error) => self.error = Some(error),
        }
    }
}

pub(crate) fn plugin(app: &mut App, project: &Path, lang: Option<&str>) {
    app.register_type::<Label3d>().register_type::<TextAlign>().register_type::<TextCase>().register_type::<Fit>().register_type::<Localized>();
    let Some(locales) = Locales::find(project).ok().filter(Locales::exists) else { return };
    let source = match locales.manifest() {
        Ok((_, manifest)) => manifest,
        Err(error) => {
            warn!("texts: {error}");
            return;
        }
    };
    let start = lang.and_then(|lang| Lang::parse(lang).map_err(|_| warn!("--lang {lang}: not a language id")).ok()).unwrap_or_else(|| source.source.clone());
    if !app.is_plugin_added::<LocalePlugin>() {
        // No `remember`: a language chosen here is never written anywhere.
        app.add_plugins(LocalePlugin { lang: Some(start), remember: None, show_missing_keys: true, ..default() });
    }
    let mut fonts = built_in(&locales, &source.built_in);
    let body = fonts.iter().position(|(role, _)| role == fauri_ui_core::DEFAULT_ROLE).map(|at| fonts.remove(at).1);
    app.init_resource::<PreviewFont>().add_systems(Startup, move |mut commands: Commands, mut assets: ResMut<Assets<bevy::text::Font>>| {
        commands.insert_resource(PreviewFont(body.map(|bytes| assets.add(bevy::text::Font::from_bytes(bytes.to_vec())))));
    });
    if !app.is_plugin_added::<Ui3dPlugin>() {
        for (role, font) in fonts {
            app.add_ui_font(&role, font);
        }
        // Without a built-in font the fonts of locales.ron draw; Bevy's own covers the rest.
        app.add_plugins(Ui3dPlugin { font: body.unwrap_or(bevy::text::DEFAULT_FONT_DATA) });
    }
    let mut texts = GameTexts { locales, index: KeyIndex::default(), error: None };
    texts.reload();
    app.insert_resource(texts).add_systems(Update, reload);
    langs::plugin(app);
    picker::plugin(app);
    write::plugin(app);
}

/// The fonts `built_in` names (paths below the assets), read once: the game builds them into
/// its program, the editor reads them from the files. The default role's first comes first.
fn built_in(locales: &Locales, named: &std::collections::BTreeMap<String, Vec<String>>) -> Vec<(String, &'static [u8])> {
    let mut fonts = Vec::new();
    for (role, files) in named {
        for file in files {
            match std::fs::read(locales.assets.join(file)) {
                Ok(bytes) if ttf_ok(&bytes) => fonts.push((role.clone(), &*Box::leak(bytes.into_boxed_slice()))),
                Ok(_) => warn!("texts: {file} is not a font"),
                Err(error) => warn!("texts: {file}: {error}"),
            }
        }
    }
    fonts
}

/// Whether the bytes are a font the mesher takes (it refuses others by panicking).
fn ttf_ok(bytes: &[u8]) -> bool {
    matches!(bytes.get(..4), Some([0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf"))
}

/// The tables read again when the engine read them again (a file changed on disk).
fn reload(mut reloaded: MessageReader<TextsReloaded>, mut texts: ResMut<GameTexts>) {
    if reloaded.read().count() > 0 {
        texts.reload();
    }
}
