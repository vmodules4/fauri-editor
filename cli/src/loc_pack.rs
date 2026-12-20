//! `fauri loc pack <lang>`: one language as a signed content pack, built the way `pack build`
//! of the engine builds one (the secret key read from the file `--key` names).

use std::path::{Path, PathBuf};

use fauri_content_packs::SecretKey;
use fauri_loc::{Lang, Locales};

use crate::Args;

pub fn pack(locales: &Locales, lang: &Lang, args: &Args) -> Result<bool, String> {
    let key_file = args.value("--key").ok_or("--key is required")?;
    let text = std::fs::read_to_string(key_file).map_err(|error| format!("{key_file}: {error}"))?;
    let key = SecretKey::from_hex(&text).map_err(|error| format!("{key_file}: {error}"))?;
    let version: u32 = args.value("--version").map_or(Ok(1), str::parse).map_err(|_| "--version must be a u32".to_owned())?;
    let name = fauri_locale::tools::lang_pack_name(lang);
    let out = args.value("--out").map_or_else(|| locales.root.join("packs").join(&name), PathBuf::from);
    let staged = std::env::temp_dir().join(format!("fauri-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staged);
    let built = fauri_loc::stage_lang_pack(locales, lang, &staged).and_then(|files| {
        let pack = fauri_content_packs::build(&staged, Path::new(&out), &name, version, &key).map_err(|error| error.to_string())?;
        Ok((files.len(), pack))
    });
    let _ = std::fs::remove_dir_all(&staged);
    let (count, pack) = built?;
    println!("{} ({count} file(s)) in {}", pack.id(), out.display());
    Ok(true)
}
