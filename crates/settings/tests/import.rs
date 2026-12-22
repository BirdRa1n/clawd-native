//! What comes from the original's settings, and that its file is only read.

use serde_json::json;
use settings::import;

const WANTED: [&str; 5] = [
    "soundMuted",
    "textScale",
    "shortcuts",
    "permissionBubblesEnabled",
    "lang",
];

#[test]
fn brings_only_what_is_wanted_and_valid() {
    let raw = json!({
        "version": 21, "soundMuted": true, "textScale": "huge", "lang": "pt-BR",
        "permissionAutomationMode": "auto-tools", "unheard": 1,
    });
    let found = import::pick(&raw, &WANTED).unwrap();
    assert_eq!(
        found,
        [("soundMuted", json!(true)), ("lang", json!("pt-BR"))]
    );
}

#[test]
fn an_older_file_is_read_as_it_meant() {
    let raw = json!({"hideBubbles": true, "shortcuts": {"togglePet": "Control+Shift+K"}});
    let found = import::pick(&raw, &WANTED).unwrap();
    assert_eq!(found[0].1["togglePet"], "CommandOrControl+Shift+K");
    assert_eq!(found[1], ("permissionBubblesEnabled", json!(false)));
    let raw = json!({"version": 16, "shortcuts": {"togglePet": "Control+Shift+K"}});
    let found = import::pick(&raw, &WANTED).unwrap();
    assert_eq!(found[0].1["togglePet"], "Control+Shift+K");
}

#[test]
fn a_newer_or_strange_file_brings_nothing() {
    for raw in [json!({"version": 22}), json!({"version": "x"}), json!([1])] {
        assert_eq!(import::pick(&raw, &WANTED), None);
    }
}

#[test]
fn the_file_is_found_and_left_as_it_was() {
    let home = std::env::temp_dir().join(format!("clawd-import-{}", std::process::id()));
    assert_eq!(import::find(&home), None);
    let folder = home.join("Library/Application Support/clawd-on-desk");
    std::fs::create_dir_all(&folder).unwrap();
    let text = "{\"version\": 21, \"lang\": \"en\"}\n";
    std::fs::write(folder.join("clawd-prefs.json"), text).unwrap();
    let file = import::find(&home).unwrap();
    assert_eq!(import::read(&file).unwrap()["lang"], "en");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    std::fs::remove_dir_all(&home).unwrap();
}
