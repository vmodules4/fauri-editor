//! The game's translated texts (`assets/locales/`, see `fauri-loc`) in the session and in
//! `fauri check`: the errors of `fauri loc check`. In the session they are problems, one per
//! file (`loc:<file>`), found again when a file below `locales/` changes; a warning (work left
//! to translators) is no problem. Neither writes the state files of translations.

use std::path::Path;
use std::time::SystemTime;

use fauri_loc::Locales;

use crate::game::Game;
use crate::service::Service;

/// The check of a project's texts; none when it has no `locales.ron`.
pub fn report(game: &Game) -> Option<fauri_loc::Report> {
    let locales = Locales::find(&game.dir).ok().filter(Locales::exists)?;
    Some(fauri_loc::check(&locales))
}

/// For `fauri check`: the errors as lines; the number of warnings said.
pub fn check(game: &Game, say: &mut dyn FnMut(String)) -> Vec<String> {
    let Some(report) = report(game) else { return Vec::new() };
    say(format!("texts: {} error(s), {} warning(s) (`fauri loc check` lists the warnings)", report.errors(), report.warnings()));
    report.findings.iter().filter(|finding| finding.is_error()).map(|finding| finding.to_string()).collect()
}

/// For the session: (key, title, text) per file with errors.
pub(crate) fn problems(game: &Game) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Vec::new();
    for finding in report(game).map(|report| report.findings).unwrap_or_default().into_iter().filter(|finding| finding.is_error()) {
        let line = match finding.line {
            0 => finding.text.clone(),
            line => format!("line {line}: {}", finding.text),
        };
        let key = format!("loc:{}", finding.file);
        match out.iter_mut().find(|(found, ..)| *found == key) {
            Some((_, _, text)) => {
                text.push('\n');
                text.push_str(&line);
            }
            None => out.push((key, finding.file.clone(), line)),
        }
    }
    out
}

impl Service {
    /// The problems of the translated texts now (`loc:<file>`): the others of before are solved.
    pub fn texts(&self, dir: &Path, problems: Vec<(String, String, String)>) {
        let mut state = self.state();
        let old: Vec<String> = state.problems_of(dir).into_iter().map(|problem| problem.key).filter(|key| key.starts_with("loc:") && !problems.iter().any(|(new, ..)| new == key)).collect();
        for key in old {
            state.problem(dir, &key, "", None);
        }
        for (key, title, text) in problems {
            state.problem(dir, &key, &title, Some(text));
        }
    }
}

/// What the files below `locales/` look like now: the newest change and how many there are.
pub(crate) fn stamp(game: &Game) -> Option<(SystemTime, usize)> {
    let locales = Locales::find(&game.dir).ok()?;
    let mut stamp = (SystemTime::UNIX_EPOCH, 0);
    walk(&locales.dir, &mut stamp);
    Some(stamp)
}

fn walk(dir: &Path, stamp: &mut (SystemTime, usize)) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            walk(&entry.path(), stamp);
        } else {
            stamp.0 = stamp.0.max(meta.modified().unwrap_or(SystemTime::UNIX_EPOCH));
            stamp.1 += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_problems_per_file_until_fixed() {
        let dir = std::env::temp_dir().join(format!("fauri-session-texts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets/locales/en")).unwrap();
        std::fs::write(dir.join("project.ron"), "(name: \"Texts\")").unwrap();
        std::fs::write(dir.join("assets/locales/locales.ron"), "(source: \"en\", languages: [(id: \"en\", name: \"English\")], tables: [\"ui\"])").unwrap();
        std::fs::write(dir.join("assets/locales/en/ui.ftl"), "a = { NOPE() }\nb = {\n").unwrap();
        let game = Game::open(&dir).unwrap();
        let mut seen = crate::watch::Seen::default();
        assert!(seen.texts_changed(&game));
        assert!(!seen.texts_changed(&game));
        let found = problems(&game);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "loc:assets/locales/en/ui.ftl");
        assert_eq!(found[0].2.lines().count(), 2, "{}", found[0].2);
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("assets/locales/en/ui.ftl"), "a = A\n").unwrap();
        std::fs::write(dir.join("assets/locales/en/new.ftl"), "").unwrap();
        assert!(seen.texts_changed(&game));
        // The new file is not listed: that is the only error left.
        assert_eq!(problems(&game).iter().map(|(key, ..)| key.as_str()).collect::<Vec<_>>(), ["loc:assets/locales/en/new.ftl"]);
        std::fs::remove_file(dir.join("assets/locales/en/new.ftl")).unwrap();
        assert!(problems(&game).is_empty());
        let mut said = Vec::new();
        assert!(check(&game, &mut |line| said.push(line)).is_empty());
        assert_eq!(said, ["texts: 0 error(s), 0 warning(s) (`fauri loc check` lists the warnings)"], "no fonts named: the engine's default font draws the letters");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
