//! The hold shows in `pmset -g assertions` while it lives, and not after.
#![cfg(target_os = "macos")]

use platform::macos::KeepAwake;
use std::process::Command;

fn listed(name: &str) -> bool {
    let out = Command::new("pmset")
        .args(["-g", "assertions"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(name)
}

#[test]
fn holds_until_dropped() {
    let name = format!("clawd-native test {}", std::process::id());
    let hold = KeepAwake::new(&name).expect("macOS gives it");
    assert!(listed(&name));
    drop(hold);
    assert!(!listed(&name));
}
