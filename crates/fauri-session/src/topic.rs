//! What the project's clients say to each other through the session ([`crate::Request::Say`],
//! heard as [`crate::Event::Said`]): each topic with its fields, so a misspelt or missing field
//! is an error where it is said, not a silent nothing where it is heard. On the wire a topic is
//! `{"topic": "camera", "data": {...}}`; Blender's add-on spells the same (`link.py`), and
//! `tests/topics.json` holds one of each as the add-on writes them, read back by a test here.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "topic", content = "data", rename_all = "snake_case")]
pub enum Topic {
    /// Show that file (an asset path) - the hub's page, `fauri open`.
    Open { file: String },
    /// The objects selected in `file`, by their lasting ids.
    Select { file: String, ids: Vec<String> },
    /// The view of `file` moved: where it is and which way it looks, in the engine's axes.
    Camera { file: String, position: [f32; 3], rotation: [f32; 4] },
    /// What the editor has open and its camera's vertical angle; `fresh`: it just connected.
    Shows {
        file: Option<String>,
        #[serde(default)]
        fresh: bool,
        #[serde(default)]
        fov: Option<f32>,
    },
    /// Where the editor's window belongs inside Blender's (`hwnd`: Blender's window; `rect`:
    /// left, top, width, height there; `holes`: Blender's menus over it). No `rect`: hidden
    /// (`hidden`, Blender's layout without the view) or a window of its own.
    Dock {
        file: Option<String>,
        #[serde(default)]
        hwnd: i64,
        #[serde(default)]
        rect: Option<[i32; 4]>,
        #[serde(default)]
        holes: Vec<[i32; 4]>,
        #[serde(default)]
        hidden: bool,
    },
    /// Blender's layout of the engine's view, asked from the editor (Alt+F7 there).
    Layout {
        file: String,
        #[serde(default)]
        to: Layout,
    },
    /// What a Blender has open: the asset its `.blend` becomes (none: no source of the game).
    File { target: Option<String>, blend: PathBuf },
    /// The session made a new scene or prefab: its `.blend` and the asset it becomes.
    Created { blend: PathBuf, target: String },
    /// The editor's key field: the label of the object with one of `ids` in `file` gets the
    /// text key `key` (`Localized`; empty: the game's code sets the text). Blender keeps it in
    /// the object and the next save exports it.
    Key { file: String, ids: Vec<String>, key: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// The one after the one shown: Blender alone, beside the view, the view alone, again.
    #[default]
    Next,
    Blender,
    Split,
    View,
}

impl Topic {
    /// The topic's name on the wire.
    pub fn name(&self) -> &'static str {
        match self {
            Topic::Open { .. } => "open",
            Topic::Select { .. } => "select",
            Topic::Camera { .. } => "camera",
            Topic::Shows { .. } => "shows",
            Topic::Dock { .. } => "dock",
            Topic::Layout { .. } => "layout",
            Topic::File { .. } => "file",
            Topic::Created { .. } => "created",
            Topic::Key { .. } => "key",
        }
    }

    /// The file it is about, for those about one.
    pub fn file(&self) -> Option<&str> {
        match self {
            Topic::Open { file } | Topic::Select { file, .. } | Topic::Camera { file, .. } | Topic::Layout { file, .. } | Topic::Key { file, .. } => Some(file),
            Topic::Shows { file, .. } | Topic::Dock { file, .. } => file.as_deref(),
            Topic::File { target, .. } => target.as_deref(),
            Topic::Created { target, .. } => Some(target),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, Request};
    use serde_json::Value;

    /// What Blender's add-on says, as it spells it: every one is understood here, and said back
    /// the same.
    #[test]
    fn the_add_ons_topics_read_and_write_back_the_same() {
        let text = include_str!("../tests/topics.json");
        let examples: Value = serde_json::from_str(text).unwrap();
        let said = examples["said"].as_array().unwrap();
        let mut names: Vec<&str> = Vec::new();
        for example in said {
            let topic: Topic = serde_json::from_value(example.clone()).unwrap_or_else(|error| panic!("{example}: {error}"));
            assert_eq!(serde_json::to_value(&topic).unwrap(), *example, "{example}");
            names.push(topic.name());
        }
        assert_eq!(names, ["select", "camera", "dock", "dock", "file"]);
        assert_eq!(examples["version"].as_u64(), Some(u64::from(fauri_contract::SESSION_VERSION)), "the add-on's examples are of another version of the session");
    }

    #[test]
    fn a_topic_keeps_the_wire_format_of_before() {
        let request: Request = serde_json::from_str(r#"{"say":{"topic":"layout","data":{"file":"scenes/a.bsn"}}}"#).unwrap();
        assert_eq!(request, Request::Say(Topic::Layout { file: "scenes/a.bsn".into(), to: Layout::Next }));
        let event = Event::Said { from: "blender".into(), said: Topic::Open { file: "scenes/a.bsn".into() } };
        let line = serde_json::to_string(&event).unwrap();
        assert_eq!(line, r#"{"said":{"from":"blender","topic":"open","data":{"file":"scenes/a.bsn"}}}"#);
        assert_eq!(serde_json::from_str::<Event>(&line).unwrap(), event);
        // A topic nobody knows, or a field missing, is an error.
        assert!(serde_json::from_str::<Request>(r#"{"say":{"topic":"jump","data":{}}}"#).is_err());
        assert!(serde_json::from_str::<Request>(r#"{"say":{"topic":"camera","data":{"file":"a"}}}"#).is_err());
    }

    /// The editor's key field, as Blender's add-on reads it (`link.py`, `texts.py`).
    #[test]
    fn a_key_is_said_with_the_file_and_the_object() {
        let said = Topic::Key { file: "scenes/menu.bsn".into(), ids: vec!["0badf00d".into()], key: "menu-play".into() };
        let line = serde_json::to_string(&Request::Say(said.clone())).unwrap();
        assert_eq!(line, r#"{"say":{"topic":"key","data":{"file":"scenes/menu.bsn","ids":["0badf00d"],"key":"menu-play"}}}"#);
        assert_eq!((said.name(), said.file()), ("key", Some("scenes/menu.bsn")));
    }
}
