//! The toolbar's choice of the language texts are shown in: the languages of `locales.ron`
//! (hidden ones too) and the pseudo-languages. A press switches every label at once; nothing is
//! saved (the editor's `LocalePlugin` has no file to remember it in).

use bevy::prelude::*;
use fauri_editor_ui::{Add, Button, Label, Tone};
use fauri_locale_core::{Lang, Locale};

use super::GameTexts;
use crate::Act;
use crate::ui::Slot;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (switch, build));
}

/// The languages to choose from, in order: the game's, then `qps-ploc`, `qps-keys`.
pub(crate) fn choices(texts: &GameTexts) -> Vec<Lang> {
    let mut langs = texts.index.langs.clone();
    langs.extend([Lang::pseudo_accents(), Lang::pseudo_keys()]);
    langs
}

fn switch(mut acts: MessageReader<Act>, mut locale: ResMut<Locale>) {
    for act in acts.read() {
        if let Act::Lang(id) = act {
            match Lang::parse(id) {
                Ok(lang) => {
                    info!("texts shown in {lang}");
                    locale.set_lang(lang);
                }
                Err(_) => warn!("{id}: not a language id"),
            }
        }
    }
}

fn build(mut commands: Commands, texts: Res<GameTexts>, locale: Res<Locale>, slots: Query<(Entity, &Slot)>, mut built: Local<Option<(Vec<Lang>, Lang)>>) {
    let shown = locale.switching_to().unwrap_or(locale.lang()).clone();
    let now = (choices(&texts), shown);
    if built.as_ref() == Some(&now) {
        return;
    }
    let Some((slot, _)) = slots.iter().find(|(_, slot)| **slot == Slot::Langs) else { return };
    commands.entity(slot).despawn_related::<Children>().with_children(|bar| {
        bar.add(Label::new(fauri_editor_ui::key("editor-text-lang")).dim().one_line());
        for lang in &now.0 {
            bar.add(Button::bar(lang.to_string(), Act::Lang(lang.to_string())).tone(if *lang == now.1 { Tone::Accent } else { Tone::Dim }));
        }
    });
    *built = Some(now);
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use bevy::prelude::*;
    use fauri_locale_core::{Lang, Locale, LocalePlugin, loc};

    use crate::Act;

    /// Every file below `dir` with its bytes.
    fn snapshot(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            match entry.path().is_dir() {
                true => snapshot(&entry.path(), out),
                false => out.push((entry.path(), std::fs::read(entry.path()).unwrap())),
            }
        }
        out.sort();
    }

    fn until(app: &mut App, done: impl Fn(&Locale) -> bool) {
        for _ in 0..2000 {
            app.update();
            if done(app.world().resource::<Locale>()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("the language did not change");
    }

    #[test]
    fn a_language_chosen_here_shows_and_is_saved_nowhere() {
        let dir = std::env::temp_dir().join(format!("fauri-editor-langs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in [("locales/locales.ron", "(source: \"en\", languages: [(id: \"en\", name: \"English\"), (id: \"ru\", name: \"Русский\")], tables: [\"menu\"])\n"), ("locales/en/menu.ftl", "menu-play = Play\n"), ("locales/ru/menu.ftl", "menu-play = Играть\n")] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        let mut before = Vec::new();
        snapshot(&dir, &mut before);
        let mut app = App::new();
        let plugin = LocalePlugin { lang: Some(Lang::parse("en").unwrap()), remember: None, ..default() };
        app.add_plugins((MinimalPlugins, AssetPlugin { file_path: dir.to_string_lossy().into_owned(), ..default() }, plugin)).add_message::<Act>().add_systems(Update, super::switch);
        until(&mut app, Locale::is_ready);
        for id in ["ru", "qps-ploc"] {
            app.world_mut().write_message(Act::Lang(id.into()));
            until(&mut app, |locale| locale.lang().to_string() == id);
            let shown = app.world().resource::<Locale>().text(&loc!("menu-play"));
            let right = if id == "ru" { shown == "Играть" } else { shown.starts_with('[') && shown.contains('~') };
            assert!(right, "{id}: {shown}");
        }
        let mut after = Vec::new();
        snapshot(&dir, &mut after);
        assert_eq!(before, after, "the game's files are as they were, and no file was added");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
