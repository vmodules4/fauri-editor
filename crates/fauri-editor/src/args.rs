//! The editor's command line: `--project <folder>` (the project to open; else the current
//! folder's), `--open <asset path>`, `--camera <x>,<y>,<z>,<yaw>,<pitch>`
//! (degrees), `--view <n>` (the file's viewpoint n, from 1, instead of framing it) and
//! `--switch <label>` (that switch on; repeatable), `--select <name>/<name>/...` (the entity
//! at that path of names selected), `--registry` (write the project's type registry file and
//! leave), `--session` (hear the project's session even with `--background`), `--dock` (the
//! window stays hidden until Blender gives it a place inside its own, or some seconds pass),
//! `--lang <id>` (the language the scene's texts are shown in, a pseudo-language too; else the
//! game's source language), `--drive <file>` (a script presses the panels' buttons and takes
//! pictures, `fauri_editor_ui::drive`: testing).
//! Switching the renderer starts the editor again
//! with them, so it opens the same file at the same place with the same switches. With the
//! shell's `--screenshot`, they make pictures of a file from its viewpoints without a person.

use bevy::prelude::*;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditorArgs {
    /// The project folder (with its `project.ron`).
    pub project: Option<std::path::PathBuf>,
    /// The file to open, an asset path (`prefabs/manual.bsn`).
    pub open: Option<String>,
    /// The camera's position, yaw and pitch (degrees).
    pub camera: Option<(Vec3, f32, f32)>,
    /// The viewpoint to start at, from 0.
    pub view: Option<usize>,
    /// The switches to turn on, by label.
    pub switches: Vec<String>,
    /// The entity to select, by its path of names below the file's root.
    pub select: Option<String>,
    /// The shader file to show as text, an asset path (`shaders/fog.wgsl`).
    pub source: Option<String>,
    /// Build the editor again as soon as it starts (as F5), then start again without this.
    pub rebuild: bool,
    /// Write the project's type registry file (`registry.json`) and leave.
    pub registry: bool,
    /// Be a client of the project's session even when unattended (`--background`).
    pub session: bool,
    /// Wait hidden for a place inside Blender's window.
    pub dock: bool,
    /// The language texts are shown in at start (`qps-ploc` too).
    pub lang: Option<String>,
    /// The language of the editor's own interface (`fauri_editor_ui::words`); else the one
    /// picked in the hub, else the system's.
    pub ui_lang: Option<String>,
    /// A script that operates the window (`fauri_editor_ui::drive`).
    pub drive: Option<std::path::PathBuf>,
}

impl EditorArgs {
    /// Takes the editor's arguments out of `args`; an unknown one is an error.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut parsed = Self::default();
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
            match flag.as_str() {
                "--project" => parsed.project = Some(value()?.into()),
                "--open" => parsed.open = Some(value()?.replace('\\', "/")),
                "--camera" => parsed.camera = Some(camera(&value()?)?),
                "--view" => parsed.view = Some(value()?.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).ok_or("--view counts from 1")?),
                "--switch" => parsed.switches.push(value()?),
                "--select" => parsed.select = Some(value()?),
                "--rebuild" => parsed.rebuild = true,
                "--registry" => parsed.registry = true,
                "--session" => parsed.session = true,
                "--dock" => parsed.dock = true,
                "--lang" => parsed.lang = Some(value()?),
                "--drive" => parsed.drive = Some(value()?.into()),
                "--ui-lang" => parsed.ui_lang = Some(value()?),
                "--source" => parsed.source = Some(value()?.replace('\\', "/")),
                _ => return Err(format!("unknown argument {flag}")),
            }
        }
        Ok(parsed)
    }

    /// The arguments that start the editor again: `args` without the renderer's and the
    /// editor's own but the project, then the renderer's switch and these.
    pub fn restart_args(&self, args: impl IntoIterator<Item = String>, native: bool) -> Vec<String> {
        let mut kept = Vec::new();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--native" | "--rebuild" | "--registry" => {}
                "--open" | "--camera" | "--view" | "--switch" | "--select" | "--source" => {
                    args.next();
                }
                _ => kept.push(arg),
            }
        }
        if native {
            kept.push("--native".into());
        }
        if let Some(open) = &self.open {
            kept.extend(["--open".into(), open.clone()]);
        }
        if let Some((at, yaw, pitch)) = self.camera {
            kept.extend(["--camera".into(), format!("{},{},{},{yaw},{pitch}", at.x, at.y, at.z)]);
        }
        if let Some(view) = self.view {
            kept.extend(["--view".into(), (view + 1).to_string()]);
        }
        for switch in &self.switches {
            kept.extend(["--switch".into(), switch.clone()]);
        }
        kept
    }
}

fn camera(text: &str) -> Result<(Vec3, f32, f32), String> {
    let numbers: Vec<f32> = text.split(',').map(|part| part.trim().parse::<f32>()).collect::<Result<_, _>>().map_err(|_| format!("--camera {text}: not numbers"))?;
    match numbers[..] {
        [x, y, z, yaw, pitch] => Ok((Vec3::new(x, y, z), yaw, pitch)),
        _ => Err(format!("--camera {text}: expected x,y,z,yaw,pitch")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split(' ').filter(|arg| !arg.is_empty()).map(String::from).collect()
    }

    #[test]
    fn the_file_and_the_camera_are_read() {
        let parsed = EditorArgs::parse(args("--project games/x --open prefabs\\manual.bsn --camera 1,2,3,90,-10 --view 2 --switch Blind --switch Grid --dock --lang qps-ploc --drive a.txt")).unwrap();
        assert!(parsed.dock && !parsed.session);
        assert_eq!((parsed.lang.as_deref(), parsed.drive), (Some("qps-ploc"), Some("a.txt".into())));
        assert_eq!(parsed.open.as_deref(), Some("prefabs/manual.bsn"));
        assert_eq!(parsed.project, Some("games/x".into()));
        assert_eq!(parsed.camera, Some((Vec3::new(1.0, 2.0, 3.0), 90.0, -10.0)));
        assert_eq!((parsed.view, parsed.switches), (Some(1), vec!["Blind".to_owned(), "Grid".to_owned()]));
        assert!(EditorArgs::parse(args("--view 0")).is_err());
        assert_eq!(EditorArgs::parse(args("")).unwrap(), EditorArgs::default());
        assert!(EditorArgs::parse(args("--camera 1,2")).is_err());
        assert!(EditorArgs::parse(args("--open")).is_err());
        assert!(EditorArgs::parse(args("--what")).is_err());
    }

    #[test]
    fn a_restart_swaps_the_renderer_and_keeps_the_rest() {
        let now = EditorArgs { open: Some("scenes/minivan.bsn".into()), camera: Some((Vec3::ONE, 45.0, 0.0)), switches: vec!["Blind".into()], ..default() };
        let restart = now.restart_args(args("--project p --windowed 800x600 --native --open old.bsn --camera 0,0,0,0,0 --view 3 --switch Old"), false);
        assert_eq!(restart, args("--project p --windowed 800x600 --open scenes/minivan.bsn --camera 1,1,1,45,0 --switch Blind"));
        assert_eq!(EditorArgs::default().restart_args(args("--mute"), true), args("--mute --native"));
    }
}
