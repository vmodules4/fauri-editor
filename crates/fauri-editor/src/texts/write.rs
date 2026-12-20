//! A key picked in the Inspector, kept where the scene comes from. The label shows it at once;
//! then:
//!
//! * a scene made in Blender (its entities carry `SourceId`): Blender is asked to give the
//!   object's label the key (`key`, through the session); its next save exports it;
//! * a scene written by hand: the key is written into the `.bsn` file's text
//!   (`fauri_loc::scene_edit`), which the editor then shows again;
//! * an entity inside a prefab's instance: not here - the prefab's own file has the label.
//!
//! A new key typed in the picker is added to the source language's table first.

use bevy::prelude::*;
use fauri_editor_ui::{Fields, Tone};
use fauri_locale_core::{Loc, Localized};
use fauri_session::Topic;
use fauri_ui_core::Label3d;

use super::GameTexts;
use super::picker::{KeyPicker, SEARCH};
use crate::session::{Link, Own};
use crate::{Act, Selected};

/// What the last key picked came to, for the entity it was picked for.
#[derive(Resource, Default)]
pub(crate) struct KeyNote(pub Option<(String, Tone, Entity)>);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<KeyNote>().add_systems(Update, pick.after(fauri_editor_ui::Heard));
}

#[allow(clippy::too_many_arguments)]
fn pick(
    mut commands: Commands,
    mut acts: MessageReader<Act>,
    selected: Res<Selected>,
    mut texts: ResMut<GameTexts>,
    own: Own,
    link: Option<Res<Link>>,
    names: Query<&Name>,
    mut labels: Query<(Option<&mut Localized>, Option<&Label3d>)>,
    mut picker: ResMut<KeyPicker>,
    mut fields: ResMut<Fields>,
    mut note: ResMut<KeyNote>,
) {
    for act in acts.read() {
        let Some(entity) = selected.0 else { continue };
        let key = match act {
            Act::PickKey(key) => key.clone(),
            Act::NewKey => {
                // A label without a key keeps its own words; a keyed one shows its key's text.
                let own_text = labels.get(entity).ok().filter(|(localized, _)| localized.is_none()).and_then(|(_, label)| label.map(|label| label.text.clone()));
                match new_key(&mut texts, fields.text(SEARCH), own_text) {
                    Ok(key) => key,
                    Err(error) => {
                        note.0 = Some((error, Tone::Bad, entity));
                        continue;
                    }
                }
            }
            _ => continue,
        };
        picker.open = None;
        fields.clear(SEARCH);
        match labels.get_mut(entity) {
            Ok((Some(mut localized), _)) => localized.key.clone_from(&key),
            _ => drop(commands.entity(entity).insert(Localized::new(Loc::new(key.clone())))),
        }
        let kept = keep(entity, &key, &texts, &own, link.as_deref(), &names);
        note.0 = Some(match kept {
            Ok(said) => (said, Tone::Good, entity),
            Err(error) => (error, Tone::Bad, entity),
        });
    }
}

/// The typed `key = Text` (or `key`, with the label's own text) added to its table.
fn new_key(texts: &mut GameTexts, typed: &str, own_text: Option<String>) -> Result<String, String> {
    let (key, text) = super::view::new_key_of(typed);
    let text = text.or(own_text.filter(|text| !text.is_empty())).unwrap_or_default();
    let table = texts.index.table_for(&key).ok_or("locales.ron lists no table")?;
    fauri_loc::add_key(&texts.locales, &table, &key, &text)?;
    texts.reload();
    Ok(key)
}

/// Keeps the key where the scene comes from; what was done, or why it was not.
fn keep(entity: Entity, key: &str, texts: &GameTexts, own: &Own, link: Option<&Link>, names: &Query<&Name>) -> Result<String, String> {
    let file = own.opened.path.clone().ok_or("no file is open")?;
    if let Some(instance) = own.instance(entity) {
        let prefab = own.instances.get(instance).map(|isa| isa.source.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        return Err(format!("shown here only: it is inside an instance of {prefab}, set the key in that file"));
    }
    if own.ids.contains(entity) {
        let id = own.id(entity, own.opened.root).ok_or("the object has no id")?;
        let said = link.is_some_and(|link| link.say(Topic::Key { file, ids: vec![id], key: key.to_owned() }));
        return match said {
            true => Ok("Blender has the key: save the scene there (Ctrl+S) to keep it".to_owned()),
            false => Err("shown here only: open this scene in Blender from the hub, then pick the key again".to_owned()),
        };
    }
    let path = names_path(entity, own, names);
    let on_disk = texts.locales.assets.join(&file);
    let text = std::fs::read_to_string(&on_disk).map_err(|error| format!("{file}: {error}"))?;
    let changed = fauri_loc::scene_edit::set_key(&text, &path, key).map_err(|error| format!("{file}: {error}"))?;
    std::fs::write(&on_disk, changed).map_err(|error| format!("{file}: {error}"))?;
    Ok(format!("written to {file}"))
}

/// The names from below the file's root entity down to `entity` (`""` for one without a
/// name). The file's root is the one child of the editor's entity of the open file.
fn names_path(entity: Entity, own: &Own, names: &Query<&Name>) -> Vec<String> {
    let holder = own.opened.root;
    let mut path: Vec<String> = std::iter::once(entity).chain(own.parents.iter_ancestors(entity)).take_while(|at| Some(*at) != holder).map(|at| names.get(at).map(|name| name.as_str().to_owned()).unwrap_or_default()).collect();
    path.pop();
    path.reverse();
    path
}
