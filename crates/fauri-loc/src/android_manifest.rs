//! A warning for the Android manifests `project.ron` names: an activity that does not handle
//! `locale` and `layoutDirection` itself (`android:configChanges`) is restarted when the
//! player changes the system language, and the game starts over. The game's manifest is its
//! own: this only says so, it never rewrites it.

use fauri_locale::tools::Finding;
use serde::Deserialize;

use crate::Locales;

/// What the activity must handle itself.
const NEEDED: [&str; 2] = ["locale", "layoutDirection"];

#[derive(Deserialize)]
struct ProjectFile {
    #[serde(default)]
    android: Vec<Build>,
}

#[derive(Deserialize)]
struct Build {
    manifest: String,
}

/// The manifests of `project.ron`'s Android builds, each once.
fn manifests(locales: &Locales) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(locales.root.join("project.ron")) else { return Vec::new() };
    let Ok(project) = ron::from_str::<ProjectFile>(&text) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for build in project.android {
        if !out.contains(&build.manifest) {
            out.push(build.manifest);
        }
    }
    out
}

/// An attribute's value inside one tag's text.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!("{name}=\""))? + name.len() + 2;
    let rest = &tag[at..];
    Some(&rest[..rest.find('"')?])
}

/// For a manifest's text: (line, what is missing) per `<activity>` that lacks something.
pub fn missing(text: &str) -> Vec<(usize, Vec<&'static str>)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(start) = text[from..].find("<activity").map(|at| at + from) {
        let end = text[start..].find('>').map_or(text.len(), |at| start + at);
        let tag = &text[start..end];
        let changes: Vec<&str> = attribute(tag, "android:configChanges").unwrap_or_default().split('|').map(str::trim).collect();
        let lacks: Vec<&'static str> = NEEDED.into_iter().filter(|need| !changes.contains(need)).collect();
        if !lacks.is_empty() {
            out.push((text[..start].matches('\n').count() + 1, lacks));
        }
        from = end;
    }
    out
}

/// Warnings for the game's Android manifests, when it has texts.
pub fn check(locales: &Locales) -> Vec<Finding> {
    let mut findings = Vec::new();
    for manifest in manifests(locales) {
        let path = locales.root.join(&manifest);
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        for (line, lacks) in missing(&text) {
            let text = format!("the activity's android:configChanges lacks {}: a change of the system language restarts the game (add them to the manifest)", lacks.join(" and "));
            findings.push(Finding::warning("android-config-changes", &locales.show(&path), line, text));
        }
    }
    findings
}
