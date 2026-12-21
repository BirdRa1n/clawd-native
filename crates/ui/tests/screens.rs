//! The Settings window's description against the settings schema and the recorded words.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use ui::{Control, Lang, Shown, not_shown, tabs, text};

fn controls() -> Vec<&'static Control> {
    (tabs().iter())
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| &section.rows)
        .map(|row| &row.control)
        .collect()
}

#[test]
fn every_key_has_a_control_or_a_reason() {
    let schema: BTreeSet<&str> = settings::FIELDS.iter().map(|f| f.key.as_str()).collect();
    let reached: BTreeSet<&str> = controls().iter().flat_map(|c| c.keys()).collect();
    let mut rules = BTreeSet::new();
    for row in tabs()
        .iter()
        .flat_map(|t| &t.sections)
        .flat_map(|s| &s.rows)
    {
        for when in row.shows_when.iter().chain(&row.enabled_when) {
            rules.insert(when.key);
        }
    }
    let reasons: BTreeSet<&str> = not_shown().iter().map(|(key, _)| *key).collect();

    let unknown: Vec<_> = (reached.iter().chain(&reasons).chain(&rules))
        .filter(|key| !schema.contains(*key))
        .collect();
    assert!(unknown.is_empty(), "not in the schema: {unknown:?}");
    let both: Vec<_> = reached.intersection(&reasons).collect();
    assert!(both.is_empty(), "a control and a reason: {both:?}");
    let missing: Vec<_> = (schema.iter())
        .filter(|key| !reached.contains(*key) && !reasons.contains(*key))
        .collect();
    assert!(missing.is_empty(), "no control and no reason: {missing:?}");
    assert_eq!(reasons.len(), not_shown().len(), "a key listed twice");
    for (key, reason) in not_shown() {
        assert!(reason.len() > 10, "{key}: say why");
    }
}

#[test]
fn every_word_exists_in_both_languages() {
    let mut words = Vec::new();
    for tab in tabs() {
        words.push(tab.title);
        words.extend(tab.subtitle);
        for section in &tab.sections {
            words.extend(section.title);
            for row in &section.rows {
                words.push(row.label);
                words.extend(row.description);
                words.extend(row.control.words());
            }
        }
    }
    words.push("settingsWindowTitle");
    for word in words {
        for lang in [Lang::English, Lang::Portuguese] {
            let found = text(lang, word);
            assert!(found.is_some_and(|t| !t.is_empty()), "{word} in {lang:?}");
        }
        assert_ne!(text(Lang::English, word), None);
    }
    assert_eq!(text(Lang::English, "rowLanguage"), Some("Language"));
    assert_eq!(text(Lang::Portuguese, "rowLanguage"), Some("Idioma"));
    assert_eq!(text(Lang::English, "noSuchWord"), None);
}

#[test]
fn tabs_and_ids_are_unique() {
    let ids: Vec<_> = tabs().iter().map(|tab| tab.id).collect();
    let unique: BTreeSet<_> = ids.iter().collect();
    assert_eq!(ids.len(), unique.len());
    assert_eq!(
        ids,
        [
            "general",
            "pet",
            "notifications",
            "sessions",
            "permissions",
            "agents",
            "shortcuts",
            "recap",
            "about"
        ]
    );
}

/// Every control reads the defaults, and what it writes back is what it read and passes the
/// schema; then the same with a value other than the default.
#[test]
fn each_value_round_trips_through_settings() {
    let mut values = settings::defaults();
    for control in controls() {
        let read = |values: &serde_json::Map<String, Value>| {
            let get = |key: &str| values.get(key).cloned().unwrap_or(Value::Null);
            control.shown(&get)
        };
        let shown = read(&values);
        let Some(shown) = shown else {
            assert!(matches!(control, Control::Button { .. }), "{control:?}");
            continue;
        };
        let get = |key: &str| values.get(key).cloned().unwrap_or(Value::Null);
        for (key, value) in control.changes(&shown, &get) {
            assert_eq!(values[key], value, "{control:?} rewrote its default");
        }

        let other = match (&shown, control) {
            (Shown::Flag(on), _) => Shown::Flag(!on),
            (Shown::Pick(at), Control::Choice { options, .. }) => {
                Shown::Pick((at + 1) % options.len())
            }
            (Shown::Amount(_), Control::Slider { max, .. } | Control::Number { max, .. }) => {
                Shown::Amount(*max)
            }
            // Each its own: the schema refuses one combination for two actions.
            (Shown::Keys(_), Control::Shortcut { action }) => {
                Shown::Keys(format!("CommandOrControl+Shift+Alt+F{}", 5 + action.len()))
            }
            other => panic!("{other:?}"),
        };
        let changes = control.changes(&other, &get);
        for (key, value) in changes {
            let valid = settings::validate_value(key, &value);
            assert_eq!(valid.as_ref(), Some(&value), "{key} refused {value}");
            values.insert(key.into(), value);
        }
        assert_eq!(read(&values), Some(other), "{control:?}");
    }
}

#[test]
fn conversions_follow_the_original() {
    let control = |key: &str| {
        controls()
            .into_iter()
            .find(|c| c.keys().contains(&key))
            .unwrap()
    };
    let shown = |key: &str, value: Value| {
        let get = move |_: &str| value.clone();
        control(key).shown(&get)
    };
    let back = |key: &str, shown: Shown| {
        let get = |k: &str| settings::defaults()[k].clone();
        control(key).changes(&shown, &get)
    };
    // The size slider goes from 1 to 100 for 0.3% to 30% of the display.
    assert_eq!(shown("size", json!("P:18")), Some(Shown::Amount(60.0)));
    assert_eq!(shown("size", json!("P:9")), Some(Shown::Amount(30.0)));
    assert_eq!(
        back("size", Shown::Amount(61.0)),
        [("size", json!("P:18.3"))]
    );
    assert_eq!(
        back("size", Shown::Amount(500.0)),
        [("size", json!("P:30"))]
    );
    // Volume and text scale in percent.
    assert_eq!(shown("soundVolume", json!(0.35)), Some(Shown::Amount(35.0)));
    assert_eq!(
        back("soundVolume", Shown::Amount(35.0)),
        [("soundVolume", json!(0.35))]
    );
    assert_eq!(
        back("textScale", Shown::Amount(123.0)),
        [("textScale", json!(1.25))]
    );
    // Times in the unit shown, as the original rounds them.
    assert_eq!(
        shown("sessionStaleMs", json!(1_200_000)),
        Some(Shown::Amount(20.0))
    );
    assert_eq!(
        back("workingStaleMs", Shown::Amount(5.0)),
        [("workingStaleMs", json!(30_000))]
    );
    // Sound on is the opposite of muted.
    assert_eq!(shown("soundMuted", json!(true)), Some(Shown::Flag(false)));
    // A shortcut changes one entry and keeps the others.
    let mut saved = settings::defaults()["shortcuts"].clone();
    let changed = back("shortcuts", Shown::Keys(String::new()));
    let toggle = control("shortcuts");
    assert!(matches!(
        toggle,
        Control::Shortcut {
            action: "togglePet"
        }
    ));
    saved["togglePet"] = Value::Null;
    assert_eq!(changed, [("shortcuts", saved)]);
}

#[test]
fn rows_show_and_enable_by_other_keys() {
    let row = |label: &str| {
        (tabs().iter())
            .flat_map(|t| &t.sections)
            .flat_map(|s| &s.rows)
            .find(|row| row.label == label)
            .unwrap()
    };
    let with = |key: &'static str, value: Value| {
        move |k: &str| {
            if k == key {
                value.clone()
            } else {
                settings::defaults()[k].clone()
            }
        }
    };
    let corner = row("rowBubbleFixedCorner");
    assert!(corner.visible(&with("bubbleFollowPet", json!(false))));
    assert!(!corner.visible(&with("bubbleFollowPet", json!(true))));
    let start = row("rowStartWithClaude");
    assert!(start.enabled(&with("manageClaudeHooksAutomatically", json!(true))));
    assert!(!start.enabled(&with("manageClaudeHooksAutomatically", json!(false))));
    assert!(row("rowLanguage").visible(&with("lang", json!("en"))));
}

#[test]
fn sessions_shows_the_quota_rows_and_footprints_its_recording() {
    let sessions = tabs().iter().find(|tab| tab.id == "sessions").unwrap();
    let titles: Vec<_> = sessions.sections.iter().map(|s| s.title).collect();
    assert_eq!(
        titles,
        [
            Some("sectionSessionHud"),
            Some("sectionQuotaRing"),
            Some("sectionAdvanced")
        ]
    );
    let quota = &sessions.sections[1];
    let keys: Vec<_> = quota
        .rows
        .iter()
        .flat_map(|row| row.control.keys())
        .collect();
    assert_eq!(
        keys,
        [
            "sessionHudShowQuota",
            "quotaRingDisplayMode",
            "quotaMergeSources",
            "quotaAlertsEnabled",
            "quotaAlertThresholds",
            "quotaRecoveryAlertsEnabled",
            "claudeQuotaCollectionEnabled"
        ]
    );
    let defaults = |k: &str| settings::defaults()[k].clone();
    let alerts_on = |k: &str| match k {
        "quotaAlertsEnabled" => json!(true),
        _ => settings::defaults()[k].clone(),
    };
    let shown = |get: &dyn Fn(&str) -> Value| -> Vec<&str> {
        (quota.rows.iter())
            .filter(|row| row.visible(get))
            .map(|row| row.label)
            .collect()
    };
    // Reminders are off by default: their rows hide, as does the merge switch.
    assert_eq!(
        shown(&defaults),
        [
            "rowQuotaRingEnabled",
            "rowQuotaRingDisplayMode",
            "quotaEnabled",
            "rowClaudeQuotaCollection"
        ]
    );
    assert_eq!(shown(&alerts_on).len(), 7);
    let thresholds = quota
        .rows
        .iter()
        .find(|r| r.label == "quotaThresholds")
        .unwrap();
    assert_eq!(
        thresholds.control.shown(&defaults),
        Some(Shown::Pick(1)),
        "20% and 10%"
    );

    let recap = tabs().iter().find(|tab| tab.id == "recap").unwrap();
    let rows = &recap.sections[0].rows;
    assert_eq!(rows[0].control.keys(), ["recapEnabled"]);
    assert_eq!(rows[0].control.shown(&defaults), Some(Shown::Flag(true)));
    assert!(matches!(
        rows[1].control,
        Control::Button {
            command: ui::Command::ClearRecap,
            ..
        }
    ));
    assert_eq!(text(Lang::Portuguese, "sidebarRecap"), Some("Rastros"));
}
