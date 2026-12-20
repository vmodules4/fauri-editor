//! Which sources changed on disk: the `.blend` files' times, looked at twice a second. A source
//! is due a second after its `.blend` (or one it links) last changed - Blender writes a file
//! in steps - and the first look takes every source as changed, so what came with `git pull`
//! while nobody watched is found too.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use crate::game::Game;
use crate::lock::Lock;
use crate::sources::Source;

const SETTLE: Duration = Duration::from_secs(1);
/// A claim older than this was left by a Blender that crashed.
const CLAIM: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Seen {
    times: HashMap<PathBuf, Option<SystemTime>>,
    due: HashMap<String, Instant>,
    list: Option<SystemTime>,
    started: bool,
    /// The files below `locales/` when last looked at; `None`: never looked.
    texts: Option<Option<(SystemTime, usize)>>,
}

fn modified(file: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|meta| meta.modified()).ok()
}

impl Seen {
    /// The import list changed since the last look (not on the first).
    pub fn list_changed(&mut self, game: &Game) -> bool {
        let now = modified(&game.list());
        let changed = self.started && now != self.list;
        self.list = now;
        changed
    }

    /// The files below `locales/` changed since the last look (the first look: always).
    pub fn texts_changed(&mut self, game: &Game) -> bool {
        let now = crate::texts::stamp(game);
        let changed = self.texts.as_ref() != Some(&now);
        self.texts = Some(now);
        changed
    }

    /// The sources to import now: changed, settled, not being exported by Blender's add-on, and
    /// not what `import.lock` says the assets are made of.
    pub fn stale(&mut self, game: &Game, sources: &[Source]) -> Vec<Source> {
        let lock = Lock::load(game);
        let files = |source: &Source| -> Vec<PathBuf> {
            let links = lock.0.get(&source.source).map(|entry| entry.links.as_slice()).unwrap_or_default();
            std::iter::once(source.blend.clone()).chain(links.iter().map(|link| game.dir.join(link))).collect()
        };
        let now: HashMap<PathBuf, Option<SystemTime>> = sources.iter().flat_map(files).map(|file| (modified(&file), file)).map(|(time, file)| (file, time)).collect();
        for source in sources {
            if !self.started || files(source).iter().any(|file| self.times.get(file) != now.get(file)) {
                self.due.insert(source.source.clone(), Instant::now() + if self.started { SETTLE } else { Duration::ZERO });
            }
        }
        self.times = now;
        self.started = true;
        let ready: Vec<String> = self.due.iter().filter(|(_, at)| **at <= Instant::now()).map(|(source, _)| source.clone()).collect();
        let mut stale = Vec::new();
        for name in ready {
            self.due.remove(&name);
            let Some(source) = sources.iter().find(|source| source.source == name) else { continue };
            let claimed = modified(&source.claim()).and_then(|at| at.elapsed().ok()).is_some_and(|age| age < CLAIM);
            if !claimed && source.blend.is_file() && !lock.fresh(game, source) {
                stale.push(source.clone());
            }
        }
        stale
    }
}
