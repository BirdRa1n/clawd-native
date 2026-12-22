//! Puts the package named in `CLAWD_PACKAGE` in the installer, with an icon, a version and a
//! manifest. Without it, as in a check of the code, the installer has nothing to install.

#[cfg(windows)]
#[path = "../desktop/build_windows.rs"]
mod windows;

use std::path::Path;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let out = Path::new(&out);
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=CLAWD_PACKAGE");
    let package = out.join("package.zip");
    match std::env::var_os("CLAWD_PACKAGE") {
        Some(from) => {
            println!("cargo::rerun-if-changed={}", Path::new(&from).display());
            std::fs::copy(&from, &package).expect("the package to install");
        }
        None => std::fs::write(&package, []).unwrap(),
    }
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        windows::add_resources(out, "clawd-native-setup", "Clawd Native Setup");
        if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|it| it == "msvc") {
            // It runs in the folder of downloads, where anything may be: libraries come only
            // from Windows.
            println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        }
    }
}
