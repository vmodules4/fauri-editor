//! `extract --dry-run`: the same work on a copy of `locales/` in the temp folder, so what it
//! says is exactly what a real run would do; the project's files stay as they are.

use std::path::Path;

use crate::{Extracted, Locales, extract};

pub fn extract_dry(locales: &Locales, remove_unused: bool) -> Result<Extracted, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or(0);
    let temp = std::env::temp_dir().join(format!("fauri-loc-dry-{}-{stamp}", std::process::id()));
    copy(&locales.dir, &temp).map_err(|error| format!("copying {} to {}: {error}", locales.show(&locales.dir), temp.display()))?;
    let copy = Locales { dir: temp.clone(), ..locales.clone() };
    let done = extract(&copy, remove_unused);
    let _ = std::fs::remove_dir_all(&temp);
    let (from, to) = (copy.show(&temp), locales.show(&locales.dir));
    let fix = |text: &mut String| *text = text.replace(&from, &to);
    let mut done = done.map_err(|mut error| {
        fix(&mut error);
        error
    })?;
    done.added.iter_mut().for_each(|(_, file)| fix(file));
    done.unused.iter_mut().for_each(|(_, file, _)| fix(file));
    done.changes.iter_mut().for_each(fix);
    Ok(done)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        match entry.file_type()?.is_dir() {
            true => copy(&entry.path(), &target)?,
            false => std::fs::copy(entry.path(), &target).map(|_| ())?,
        }
    }
    Ok(())
}
