//! A shader file picked in the Project panel: its text, shown in the Inspector while the open
//! scene or material stays in the view - so an edit saved in a text editor is seen both as text
//! and, where the shader is loaded from the assets folder, on what is drawn with it. Read again
//! twice a second. Selecting an entity or opening another file puts the Inspector back.

use bevy::prelude::*;

use crate::{Act, files::{ViewerFiles, is_shader}};

/// How many lines are shown.
const LINES: usize = 400;

#[derive(Resource, Default)]
pub(crate) struct Source {
    pub path: Option<String>,
    pub lines: Vec<String>,
    next_read: f32,
}

pub(crate) fn plugin(app: &mut App, path: Option<String>) {
    app.insert_resource(Source { path, ..default() }).add_systems(Update, (pick, read).chain());
}

fn pick(mut acts: MessageReader<Act>, mut source: ResMut<Source>) {
    for act in acts.read() {
        let path = match act {
            Act::Open(path) if is_shader(path) => Some(path.clone()),
            Act::Open(_) | Act::Step(_) | Act::Select(Some(_)) => None,
            _ => continue,
        };
        if source.path != path {
            *source = Source { path, ..default() };
        }
    }
}

fn read(time: Res<Time<Real>>, files: Res<ViewerFiles>, mut source: ResMut<Source>) {
    let now = time.elapsed_secs();
    let Some(path) = source.path.clone().filter(|_| now >= source.next_read) else { return };
    // Only different text counts as a change (the panel is built again on a change).
    source.bypass_change_detection().next_read = now + 0.5;
    let lines = lines(&std::fs::read_to_string(files.dir.join(&path)).unwrap_or_else(|error| format!("cannot read: {error}")));
    if source.lines != lines {
        source.lines = lines;
    }
}

/// The text as numbered lines, tabs as spaces, at most [`LINES`].
fn lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text.lines().take(LINES).enumerate().map(|(index, line)| format!("{:>3}  {}", index + 1, line.replace('\t', "    "))).collect();
    if text.lines().count() > LINES {
        lines.push(format!("     ... ({} lines in all)", text.lines().count()));
    }
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn lines_are_numbered() {
        assert_eq!(super::lines("a\n\tb\n"), ["  1  a", "  2      b"]);
    }
}
