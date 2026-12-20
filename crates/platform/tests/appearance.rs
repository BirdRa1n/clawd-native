//! The system's dark mode, as `defaults` reports it.

#[cfg(target_os = "macos")]
fn main() {
    let output = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .unwrap();
    let dark = String::from_utf8_lossy(&output.stdout)
        .trim()
        .eq_ignore_ascii_case("dark");
    assert_eq!(platform::macos::system_is_dark(), dark);
    // Watching and stopping is harmless.
    drop(platform::macos::AppearanceMonitor::new(|| {}));
    println!("appearance: ok (dark: {dark})");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
