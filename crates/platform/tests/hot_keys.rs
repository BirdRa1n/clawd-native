//! Global shortcuts: every key the settings can name has a key code, and a combination is
//! held until let go.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use clawd_core::shortcuts::Accelerator;
    use objc2::MainThreadMarker;
    use platform::macos::{HotKeys, key_code};

    let mtm = MainThreadMarker::new().expect("main thread");

    let mut keys: Vec<String> = ('A'..='Z').chain('0'..='9').map(String::from).collect();
    keys.extend((1..=20).map(|n| format!("F{n}")));
    for named in [
        "Space",
        "Tab",
        "Enter",
        "Escape",
        "Up",
        "Down",
        "Left",
        "Right",
        "Backspace",
        "Delete",
        "Insert",
        "Home",
        "End",
        "PageUp",
        "PageDown",
    ] {
        keys.push(named.into());
    }
    for key in &keys {
        assert!(key_code(key).is_some(), "{key}");
    }
    // Different keys, different codes.
    let mut codes: Vec<u32> = keys.iter().filter_map(|k| key_code(k)).collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), keys.len());
    // macOS has no F21 to F24.
    assert_eq!(key_code("F21"), None);

    let rare = Accelerator::parse("Cmd+Control+Shift+Alt+F19").unwrap();
    let hot_keys = HotKeys::new(mtm, |_| {});
    assert!(hot_keys.register(1, &rare), "a free combination");
    assert!(hot_keys.register(1, &rare), "the same again is kept");
    let other = HotKeys::new(mtm, |_| {});
    assert!(!other.register(7, &rare), "taken while held");
    hot_keys.unregister(1);
    assert!(other.register(7, &rare), "free once let go");
    drop(other);
    assert!(hot_keys.register(2, &rare), "free after a drop");
    let f21 = Accelerator::parse("Cmd+F21").unwrap();
    assert!(!hot_keys.register(3, &f21), "no such key");
    println!("hot keys: ok");
}
