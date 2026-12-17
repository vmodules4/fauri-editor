//! The build script of the hub's four programs: the same code gives the same file. Microsoft's
//! linker writes the time of the build into a program, so one whose code did not change differed
//! in every release and each hub downloaded it again. `/Brepro` puts a hash of the program there
//! instead. The hash also covers the link to the debug file (`.pdb`), which is new with every
//! build, so a release is linked without one: the hub never carried it.

fn main() {
    // Nothing else of the package matters here: do not run again when its sources change.
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_ENV");
    let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|set| set == value);
    if is("CARGO_CFG_TARGET_ENV", "msvc") && is("PROFILE", "release") {
        println!("cargo:rustc-link-arg-bins=/Brepro");
        println!("cargo:rustc-link-arg-bins=/DEBUG:NONE");
    }
}
