use clawd_core::{Shown, State};

/// The drawing for what is shown.
pub fn clip_for(shown: Shown) -> &'static str {
    match (shown.state, shown.tier) {
        (State::Idle, _) => "idle",
        (State::Thinking, _) => "thinking",
        (State::Working | State::Executing, 1) => "working",
        (State::Working | State::Executing, 2) => "working-2",
        (State::Working | State::Executing, _) => "working-3",
        (State::Juggling, 1) => "juggling",
        (State::Juggling, _) => "juggling-2",
        (State::Attention, _) => "attention",
        (State::Error, _) => "error",
        (State::Notification, _) => "notification",
        (State::Sweeping, _) => "sweeping",
        (State::Carrying, _) => "carrying",
        (State::Yawning, _) => "yawning",
        (State::Dozing, _) => "dozing",
        (State::Collapsing | State::Sleeping, _) => "sleep",
        (State::Waking, _) => "waking",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_its_own_drawing() {
        let names = [
            "idle",
            "thinking",
            "working",
            "executing",
            "juggling",
            "attention",
            "error",
            "notification",
            "sweeping",
            "carrying",
            "yawning",
            "dozing",
            "collapsing",
            "sleeping",
            "waking",
        ];
        let mut clips = std::collections::BTreeSet::new();
        for name in names {
            let state = State::from_name(name).unwrap();
            for tier in 1..=3 {
                let clip = clip_for(Shown { state, tier });
                let file = std::path::Path::new(env!("OUT_DIR"))
                    .join(clip)
                    .join("clip.json");
                assert!(file.is_file(), "{name}");
                clips.insert(clip);
            }
        }
        // Executing looks like working, and collapsing like sleeping.
        assert_eq!(clips.len(), 16);
    }
}
