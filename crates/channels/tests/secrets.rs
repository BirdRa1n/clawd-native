//! The secrets store: the Keychain in the app, memory in tests. The real Keychain is never used
//! here.

use channels::secrets::{Memory, Secrets, mask, mask_telegram};

#[test]
fn memory_store_keeps_and_forgets() {
    let store = Memory::default();
    assert_eq!(store.get("telegram-bot-token"), None);
    store.set("telegram-bot-token", "123:abc").unwrap();
    assert_eq!(store.get("telegram-bot-token").as_deref(), Some("123:abc"));
    store.delete("telegram-bot-token").unwrap();
    assert_eq!(store.get("telegram-bot-token"), None);
    // Deleting what is not there is fine.
    store.delete("telegram-bot-token").unwrap();
}

#[test]
fn masks_as_the_original() {
    // slack-notify-settings.js and feishu-approval-settings.js `maskSecret`.
    assert_eq!(mask("  xoxb-123456789 "), "xoxb......6789");
    assert_eq!(mask("short"), "****");
    assert_eq!(mask("  "), "");
    // telegram-approval-settings.js `maskTelegramBotToken`: the part after the bot id.
    assert_eq!(
        mask_telegram("123456:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdef"),
        "ABCD……cdef"
    );
    assert_eq!(mask_telegram("123:short"), "••••");
    assert_eq!(mask_telegram(""), "");
}

/// Only by hand, as it uses the real store: `cargo test -p channels -- --ignored credential`.
/// Its entry has a name that nothing else uses, and goes away.
#[cfg(windows)]
#[test]
#[ignore = "uses the real Credential Manager"]
fn the_credential_manager_keeps_and_forgets() {
    let store = channels::secrets::Keychain;
    let account = format!("test-{}", std::process::id());
    assert_eq!(store.get(&account), None);
    store.set(&account, "ação:123").unwrap();
    let kept = store.get(&account);
    store.set(&account, "other").unwrap();
    let changed = store.get(&account);
    store.delete(&account).unwrap();
    assert_eq!(kept.as_deref(), Some("ação:123"));
    assert_eq!(changed.as_deref(), Some("other"));
    assert_eq!(store.get(&account), None);
    store.delete(&account).unwrap();
}
