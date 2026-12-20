//! `fauri loc pack`: the files of one language's pack (its tables, its own assets, the fonts
//! only it uses), copied out of the project into a folder the pack is built from.

use std::path::Path;

use fauri_locale::Lang;
use fauri_locale::tools::lang_pack_files;

use crate::Locales;

/// Copies the files of `lang`'s pack from the project's assets into `into`, at the same paths
/// under it; returns those paths. A listed file that is not there is an error.
pub fn stage_lang_pack(locales: &Locales, lang: &Lang, into: &Path) -> Result<Vec<String>, String> {
    let (_, manifest) = locales.manifest()?;
    if manifest.language(lang).is_none() {
        return Err(format!("{lang} is not a language of locales.ron (`fauri loc add {lang}`)"));
    }
    let folder = locales.dir.strip_prefix(&locales.assets).map_err(|_| "the locales folder is not in the assets folder".to_owned())?;
    let folder = folder.to_string_lossy().replace('\\', "/");
    let files = lang_pack_files(&manifest, &folder, lang);
    for file in &files {
        let (from, to) = (locales.assets.join(file), into.join(file));
        std::fs::create_dir_all(to.parent().unwrap_or(into)).map_err(|error| format!("{}: {error}", to.display()))?;
        std::fs::copy(&from, &to).map_err(|error| format!("{}: {error}", locales.show(&from)))?;
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_the_tables_and_assets_of_one_language() {
        let root = std::env::temp_dir().join(format!("fauri-loc-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let locales = root.join("assets/locales");
        let manifest = "(source: \"en\", languages: [(id: \"en\", name: \"English\"), (id: \"ru\", name: \"Русский\", assets: [\"logo.png\"])], tables: [\"menu\"])";
        for (file, text) in [("locales.ron", manifest), ("en/menu.ftl", "menu-play = Play\n"), ("ru/menu.ftl", "menu-play = Играть\n"), ("ru/assets/logo.png", "png")] {
            std::fs::create_dir_all(locales.join(file).parent().unwrap()).unwrap();
            std::fs::write(locales.join(file), text).unwrap();
        }
        let found = Locales::find(&root).unwrap();
        let out = root.join("staged");
        let files = stage_lang_pack(&found, &Lang::parse("ru").unwrap(), &out).unwrap();
        assert_eq!(files, ["locales/ru/menu.ftl", "locales/ru/assets/logo.png"]);
        assert_eq!(std::fs::read_to_string(out.join("locales/ru/menu.ftl")).unwrap(), "menu-play = Играть\n");
        assert!(!out.join("locales/en").exists());
        assert!(stage_lang_pack(&found, &Lang::parse("de").unwrap(), &root.join("de")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
