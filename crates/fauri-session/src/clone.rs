//! A project taken from a Git repository, by the machine's own Git (with its own sign-in): the
//! files, then the big ones Git LFS keeps.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::follow::follow;
use crate::step::{Say, Step};

/// The folder name a repository's address makes: `https://host/team/my-game.git` -> `my-game`.
pub fn name(url: &str) -> Option<String> {
    let name = url.trim().trim_end_matches('/').rsplit(['/', ':']).next()?.trim_end_matches(".git");
    let fine = !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (fine && url.contains([':', '/'])).then(|| name.to_owned())
}

/// The stages of a clone as Git names them, where each starts and ends on the bar, and the
/// word for the person. The files of LFS come last and are most of a game.
const STAGES: [(&str, f32, f32, &str); 4] = [
    ("Receiving objects:", 0.0, 0.35, "Downloading the history"),
    ("Resolving deltas:", 0.35, 0.4, "Putting the history together"),
    ("Updating files:", 0.4, 0.5, "Writing the files"),
    ("Filtering content:", 0.4, 1.0, "Downloading the big files"),
];

/// What a progress line of Git's says: `Receiving objects:  45% (9/20), 12.00 MiB | 3.00 MiB/s`.
fn step(line: &str) -> Option<Step> {
    let (_, from, to, word) = STAGES.iter().find(|(stage, ..)| line.trim_start().starts_with(stage))?;
    let (percent, rest) = line.split_once(':')?.1.split_once('%')?;
    let part = percent.trim().parse::<f32>().ok()? / 100.0;
    let amount = rest.split_once("), ").map_or(String::new(), |(_, amount)| format!(": {}", amount.trim_end_matches(", done.").replace(" | ", ", ")));
    Some(Step::new(format!("{word}{amount}"), from + (to - from) * part))
}

/// Clones `url` into a new folder of `parent`; the folder.
pub fn clone(url: &str, parent: &Path, say: Say) -> Result<PathBuf, String> {
    let name = name(url).ok_or_else(|| format!("{url} is no repository's address"))?;
    let folder = parent.join(name);
    if folder.exists() {
        return Err(format!("{} is there already", folder.display()));
    }
    std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    say(Step::unknown("Asking the repository..."));
    let mut git = Command::new("git");
    // `--`: an address never becomes an option. A question in a terminal nobody sees would
    // hang; the sign-in window of Git's own credential manager still comes up.
    git.args(["clone", "--progress", "--recurse-submodules", "--"]).arg(url.trim()).arg(&folder).env("GIT_TERMINAL_PROMPT", "0");
    let done = follow(&mut git, say, &mut step).map_err(|error| format!("{error} (is Git installed? git-scm.com)"))?;
    if done.ok { Ok(folder) } else { Err(done.tail(4)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_named_by_the_address() {
        assert_eq!(name("https://example.org/team/my-game.git").as_deref(), Some("my-game"));
        assert_eq!(name("git@example.org:team/my-game").as_deref(), Some("my-game"));
        assert_eq!((name("my-game"), name("https://example.org/a b"), name("https://example.org/..")), (None, None, None));
    }

    #[test]
    fn git_says_how_far_it_is() {
        let received = step("Receiving objects:  50% (10/20), 12.00 MiB | 3.00 MiB/s").unwrap();
        assert_eq!((received.text.as_str(), received.part), ("Downloading the history: 12.00 MiB, 3.00 MiB/s", Some(0.175)));
        assert_eq!(step("Filtering content: 100% (9/9), 90.00 MiB | 9.00 MiB/s, done.").unwrap().part, Some(1.0));
        assert_eq!(step("remote: Counting objects: 100% (9/9), done."), None);
    }
}
