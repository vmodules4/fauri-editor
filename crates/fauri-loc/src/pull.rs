//! `fauri loc pull`: the spreadsheet `locales.ron` names (`sheet:`, published to the web as
//! CSV) downloaded and imported. Reading only: writing to the sheet would need its owner's
//! key, so the owner pastes in what `fauri loc export --to csv` writes.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::export::Format;
use crate::{ImportOptions, Imported, Locales, csv, import_sheet};

/// The largest sheet taken: far above any game's texts.
pub const LIMIT: u64 = 20 * 1024 * 1024;

pub fn pull(locales: &Locales, options: &ImportOptions) -> Result<Imported, String> {
    let (_, manifest) = locales.manifest()?;
    let url = manifest.sheet.ok_or("locales.ron names no `sheet`: publish the spreadsheet to the web as CSV and write its address there (`sheet: \"https://…\"`)")?;
    let text = download(&url)?;
    let sheet = csv::read(&text).map_err(|error| format!("{url}: {error}"))?;
    import_sheet(locales, &sheet, Format::Csv, options)
}

/// The text at an http(s) address, through the system's `curl` (as the hub downloads):
/// redirects followed, at most [`LIMIT`] bytes, a web page refused.
pub fn download(url: &str) -> Result<String, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or(0);
    let part = std::env::temp_dir().join(format!("fauri-loc-pull-{}-{stamp}.csv", std::process::id()));
    let mut curl = Command::new(system_curl());
    curl.args(["--location", "--max-redirs", "10", "--proto", "=http,https", "--proto-redir", "=http,https", "--fail", "--silent", "--show-error", "--max-filesize"]).arg(LIMIT.to_string()).arg("--output").arg(&part).arg(url);
    let done = curl.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).output().map_err(|error| format!("cannot start curl: {error}"))?;
    let bytes = std::fs::read(&part).unwrap_or_default();
    let _ = std::fs::remove_file(&part);
    if !done.status.success() {
        return Err(format!("downloading {url} failed: {}", String::from_utf8_lossy(&done.stderr).trim()));
    }
    if bytes.len() as u64 > LIMIT {
        return Err(format!("{url} is larger than {} MB: not a sheet of texts", LIMIT / 1024 / 1024));
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{url} is not UTF-8 text"))?;
    let start = text.trim_start_matches('\u{feff}').trim_start().get(..15).unwrap_or_default().to_ascii_lowercase();
    if start.starts_with("<!doctype html") || start.starts_with("<html") {
        return Err(format!("{url} gave a web page, not CSV (a sign-in page?): in Google Sheets use File → Share → Publish to web, as CSV, and put that address in `sheet`"));
    }
    Ok(text)
}

/// Windows' own `curl.exe` before one on the PATH.
fn system_curl() -> std::path::PathBuf {
    let own = std::env::var_os("SystemRoot").map(|root| Path::new(&root).join("System32").join("curl.exe")).filter(|file| file.is_file());
    own.unwrap_or_else(|| "curl".into())
}
