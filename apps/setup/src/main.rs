//! The installer for Windows. It has the package of the app in itself, and puts it in a folder
//! of the owner's choice, for this account and without an administrator. The app updates itself
//! from there on (`apps/desktop/src/updating.rs`) and takes itself away (`uninstalling.rs`).
//!
//! `--quiet [--folder <folder>] [--no-desktop-icon]` installs without a window.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
mod folder;
#[cfg(windows)]
mod installing;
#[cfg(windows)]
mod pages;

#[cfg(windows)]
fn main() {
    if let Err(why) = pages::run() {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This installer is only for Windows.");
}
