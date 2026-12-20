//! The APK's contents put together: the stripped application library and the libraries the
//! crates bring, the manifest (aapt2), the online files, the assets; then aligned and signed
//! with the project's debug key.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use zip::{ZipArchive, ZipWriter};
use zip::write::SimpleFileOptions;

use crate::apk::Online;
use crate::sdk::Sdk;
use crate::{check, output, status};

pub struct Contents {
    pub library: PathBuf,
    pub abi: String,
    pub triple: &'static str,
    /// Folders with one folder of libraries per ABI.
    pub libs: Vec<PathBuf>,
    pub manifest: PathBuf,
    pub assets: PathBuf,
    pub keystore: PathBuf,
    /// Added to the manifest when online.
    pub permissions: Vec<String>,
    /// The application's name per language (id, name), the source first; none keeps the
    /// manifest's own label.
    pub app_names: Vec<(String, String)>,
}

fn io(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The manifest as the APK needs it: Java code (`hasCode`) only with the online files, and the
/// online permissions with them.
pub fn manifest(text: &str, online: bool, permissions: &[String]) -> String {
    let code = text.replace("android:hasCode=\"true\"", "android:hasCode=\"{code}\"").replace("android:hasCode=\"false\"", "android:hasCode=\"{code}\"").replace("{code}", if online { "true" } else { "false" });
    if !online || permissions.is_empty() {
        return code;
    }
    let lines: String = permissions.iter().map(|name| format!("    <uses-permission android:name=\"{name}\" />\n")).collect();
    code.replacen("\n    <application", &format!("\n{lines}\n    <application"), 1)
}

pub fn pack(sdk: &Sdk, stage: &Path, contents: &Contents, online: Option<&Online>, apk: &Path) -> Result<(), String> {
    let clock = Instant::now();
    let _ = std::fs::remove_dir_all(stage);
    let lib_dir = stage.join("lib").join(&contents.abi);
    std::fs::create_dir_all(&lib_dir).map_err(io)?;
    let tools = sdk.toolchain().join("bin");
    let exe = std::env::consts::EXE_SUFFIX;
    let name = contents.library.file_name().ok_or("no library")?;
    check(status(Command::new(tools.join(format!("llvm-strip{exe}"))).arg("--strip-unneeded").arg("-o").arg(lib_dir.join(name)).arg(&contents.library))?, "strip")?;
    for folder in contents.libs.iter().chain(online.map(|online| &online.libs)) {
        for item in std::fs::read_dir(folder.join(&contents.abi)).into_iter().flatten().flatten() {
            if item.path().extension().is_some_and(|ext| ext == "so") {
                std::fs::copy(item.path(), lib_dir.join(item.file_name())).map_err(io)?;
            }
        }
    }
    // C++ dependencies link the NDK's shared C++ library, which the APK has to carry itself.
    let needed = output(Command::new(tools.join(format!("llvm-readelf{exe}"))).arg("-d").arg(lib_dir.join(name)))?;
    if needed.contains("libc++_shared.so") {
        let shared = sdk.toolchain().join("sysroot/usr/lib").join(contents.triple).join("libc++_shared.so");
        std::fs::copy(shared, lib_dir.join("libc++_shared.so")).map_err(io)?;
    }

    let staged = stage.join("AndroidManifest.xml");
    let text = std::fs::read_to_string(&contents.manifest).map_err(|error| format!("{}: {error}", contents.manifest.display()))?;
    let mut text = manifest(&text, online.is_some(), &contents.permissions);
    let mut link = Command::new(sdk.build_tool("aapt2"));
    link.arg("link");
    if !contents.app_names.is_empty() {
        let (res, compiled) = (stage.join("res"), stage.join("res.zip"));
        let folders = crate::res::write(&res, &contents.app_names)?;
        check(status(Command::new(sdk.build_tool("aapt2")).arg("compile").arg("--dir").arg(&res).arg("-o").arg(&compiled))?, "aapt2 compile")?;
        println!("app name {} language folder(s): {}", folders.len(), folders.join(" "));
        text = crate::res::label(&text);
        link.arg(&compiled);
    }
    std::fs::write(&staged, text).map_err(io)?;
    let linked = stage.join("linked.apk");
    check(status(link.arg("-o").arg(&linked).arg("--manifest").arg(&staged).arg("-I").arg(&sdk.platform_jar))?, "aapt2")?;

    // A new archive with aapt2's entries copied as they are: appending to its archive leaves
    // local headers that differ from the central directory (zipalign warns).
    let unaligned = stage.join("unaligned.apk");
    let mut zip = ZipWriter::new(File::create(&unaligned).map_err(io)?);
    let mut aapt = ZipArchive::new(File::open(&linked).map_err(io)?).map_err(io)?;
    for index in 0..aapt.len() {
        zip.raw_copy_file(aapt.by_index_raw(index).map_err(io)?).map_err(io)?;
    }
    let mut add = |file: &Path, entry: String| -> Result<(), String> {
        zip.start_file(entry, SimpleFileOptions::default()).map_err(io)?;
        std::io::copy(&mut File::open(file).map_err(io)?, &mut zip).map_err(io)?;
        Ok(())
    };
    for item in std::fs::read_dir(&lib_dir).map_err(io)?.flatten() {
        add(&item.path(), format!("lib/{}/{}", contents.abi, item.file_name().to_string_lossy()))?;
    }
    if let Some(online) = online {
        add(&online.dex, "classes.dex".into())?;
    }
    // At the APK's asset root: Bevy's Android reader opens paths relative to it.
    for root in [Some(&contents.assets), online.map(|online| &online.assets)].into_iter().flatten() {
        for file in files(root) {
            let relative = file.strip_prefix(root).map_err(io)?.to_string_lossy().replace('\\', "/");
            add(&file, format!("assets/{relative}"))?;
        }
    }
    zip.finish().map_err(io)?;
    println!("package  {} s", clock.elapsed().as_secs());

    let clock = Instant::now();
    std::fs::create_dir_all(apk.parent().unwrap_or(Path::new("."))).map_err(io)?;
    check(status(Command::new(sdk.build_tool("zipalign")).args(["-f", "-p", "4"]).arg(&unaligned).arg(apk))?, "zipalign")?;
    sign(sdk, &contents.keystore, apk)?;
    println!("sign     {} s", clock.elapsed().as_secs());
    println!("APK  {}  ({:.1} MB)", apk.display(), std::fs::metadata(apk).map_err(io)?.len() as f64 / 1048576.0);
    Ok(())
}

/// Every file under `dir`, in a stable order.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for item in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if item.path().is_dir() { folders.push(item.path()) } else { found.push(item.path()) }
        }
    }
    found.sort();
    found
}

/// Signed with the debug key (made on first use).
fn sign(sdk: &Sdk, keystore: &Path, apk: &Path) -> Result<(), String> {
    let java = |command: &mut Command| {
        let path = std::env::join_paths(std::iter::once(sdk.jdk.join("bin")).chain(std::env::var_os("PATH").iter().flat_map(std::env::split_paths))).unwrap_or_default();
        command.env("JAVA_HOME", &sdk.jdk).env("PATH", path);
    };
    if !keystore.is_file() {
        let mut keytool = Command::new(sdk.jdk.join("bin").join(format!("keytool{}", std::env::consts::EXE_SUFFIX)));
        keytool.args(["-genkeypair", "-keystore"]).arg(keystore).args(["-storepass", "android", "-keypass", "android", "-alias", "androiddebugkey", "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000", "-dname", "CN=Android Debug,O=Android,C=US"]);
        java(&mut keytool);
        check(status(&mut keytool)?, "keytool")?;
    }
    let mut signer = Command::new(sdk.build_tool("apksigner"));
    signer.args(["sign", "--ks"]).arg(keystore).args(["--ks-pass", "pass:android", "--key-pass", "pass:android", "--ks-key-alias", "androiddebugkey"]).arg(apk);
    java(&mut signer);
    check(status(&mut signer)?, "apksigner")?;
    let mut verify = Command::new(sdk.build_tool("apksigner"));
    verify.arg("verify").arg(apk);
    java(&mut verify);
    check(status(&mut verify)?, "APK signature check")?;
    let _ = std::fs::remove_file(apk.with_extension("apk.idsig"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::manifest;

    #[test]
    fn the_manifest_says_whether_there_is_code() {
        let text = "<manifest>\n    <application android:hasCode=\"true\">\n";
        assert_eq!(manifest(text, false, &["x".into()]), "<manifest>\n    <application android:hasCode=\"false\">\n");
        let online = manifest(&text.replace("true", "false"), true, &["android.permission.RECORD_AUDIO".into()]);
        assert_eq!(online, "<manifest>\n    <uses-permission android:name=\"android.permission.RECORD_AUDIO\" />\n\n    <application android:hasCode=\"true\">\n");
    }
}
