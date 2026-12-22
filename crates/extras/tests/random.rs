//! Names and secrets come from the system's random source, on every system.

#[test]
fn never_zeros_and_never_twice() {
    let one = extras::js::random_bytes(32);
    assert_eq!(one.len(), 32);
    assert!(one.iter().any(|byte| *byte != 0));
    assert_ne!(one, extras::js::random_bytes(32));
    assert_eq!(extras::js::random_hex(4).len(), 8);
}
