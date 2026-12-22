//! The Performance tab: the computer, the profiles, and each thing that moves. It is kept in this
//! app's own `performance`, as the original has nothing like it; watching the cursor and resting
//! are the original's own settings, which a profile picks too.

use super::settings_window::{Target, say};
use super::{App, with_app};
use platform::hardware::{Hardware, icon};
use platform::native::{
    Change, Input, Page, PageRow, PageSection, reduce_motion, refresh_rate, screens,
};
use platform::{Motion, Pace, set_motion};
use serde_json::{Map, Value};
use std::cell::{Cell, RefCell};
use ui::Lang;

#[derive(Default)]
pub(super) struct Computer {
    found: RefCell<Option<Hardware>>,
    asked: Cell<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PerformanceRow {
    Profile,
    Pet,
    Screens,
    Move(usize),
    /// Follows the cursor with its eyes.
    Eyes,
    /// Stands still after a while with nothing to do.
    Rests,
    /// Runs off with the cursor when teased; no profile picks it.
    Tantrums,
}

/// What a profile picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Picks {
    motion: Motion,
    eyes: bool,
    rests: bool,
}

const PROFILES: [&str; 5] = [
    "ownProfilePotato",
    "ownProfileLow",
    "ownProfileBalanced",
    "ownProfileHigh",
    "ownProfileRocket",
];

fn profile(at: usize) -> Picks {
    let usual = Motion::default();
    match at {
        0 => Picks {
            motion: Motion {
                pet: Pace::Still,
                screens: Pace::PerSecond(30),
                entrances: false,
                landscape: false,
                screen_pet: false,
                fades: false,
                reactions: false,
                landing: false,
                rings: false,
            },
            eyes: false,
            rests: true,
        },
        1 => Picks {
            motion: Motion {
                pet: Pace::PerSecond(12),
                screens: Pace::PerSecond(30),
                landscape: false,
                screen_pet: false,
                fades: false,
                rings: false,
                ..usual
            },
            eyes: true,
            rests: true,
        },
        _ => Picks {
            motion: Motion {
                pet: match at {
                    3 => Pace::PerSecond(30),
                    4 => Pace::Display,
                    _ => usual.pet,
                },
                ..usual
            },
            eyes: true,
            rests: false,
        },
    }
}

/// Which profile these are, if any.
fn profile_of(picks: Picks) -> Option<usize> {
    (0..PROFILES.len()).find(|at| profile(*at) == picks)
}

const PET_PACES: [Pace; 5] = [
    Pace::Still,
    Pace::PerSecond(12),
    Pace::PerSecond(24),
    Pace::PerSecond(30),
    Pace::Display,
];
const SCREEN_PACES: [Pace; 2] = [Pace::PerSecond(30), Pace::Display];

type Part = fn(&mut Motion) -> &mut bool;

/// Each with its name in the file and its words.
const MOVES: [(&str, &str, Part); 7] = [
    ("entrances", "ownMoveEntrances", |it| &mut it.entrances),
    ("landscape", "ownMoveLandscape", |it| &mut it.landscape),
    ("screenPet", "ownMoveScreenPet", |it| &mut it.screen_pet),
    ("fades", "ownMoveFades", |it| &mut it.fades),
    ("reactions", "ownMoveReactions", |it| &mut it.reactions),
    ("landing", "ownMoveLanding", |it| &mut it.landing),
    ("rings", "ownMoveRings", |it| &mut it.rings),
];

fn written(pace: Pace) -> Value {
    match pace {
        Pace::Still => 0.into(),
        Pace::PerSecond(times) => times.into(),
        Pace::Display => "display".into(),
    }
}

/// What is not there, or is not one of the choices, is as the app comes.
pub fn read_motion(saved: Option<&Value>) -> Motion {
    let mut motion = Motion::default();
    let Some(saved) = saved else { return motion };
    let pace = |key: &str, choices: &[Pace]| {
        (choices.iter().copied()).find(|pace| written(*pace) == saved[key])
    };
    motion.pet = pace("pet", &PET_PACES).unwrap_or(motion.pet);
    motion.screens = pace("screens", &SCREEN_PACES).unwrap_or(motion.screens);
    for (key, _, part) in MOVES {
        if let Some(on) = saved[key].as_bool() {
            *part(&mut motion) = on;
        }
    }
    motion
}

fn saved_motion(mut motion: Motion) -> Value {
    let mut saved = Map::new();
    saved.insert("pet".into(), written(motion.pet));
    saved.insert("screens".into(), written(motion.screens));
    for (key, _, part) in MOVES {
        saved.insert(key.into(), (*part(&mut motion)).into());
    }
    Value::Object(saved)
}

/// A few lines about the computer.
fn about(lang: Lang, found: &Hardware, display: Option<[f64; 2]>, rate: u32) -> String {
    let mut lines = vec![found.os.clone()];
    let mut chip = found.chip.clone();
    if found.cores > 0 {
        chip = format!("{chip}, {} {}", found.cores, say(lang, "ownCores"));
    }
    if let Some([fast, frugal]) = found.kinds {
        let (fast_word, frugal_word) = (say(lang, "ownCoresFast"), say(lang, "ownCoresFrugal"));
        chip = format!("{chip} ({fast} {fast_word}, {frugal} {frugal_word})");
    }
    lines.push(chip);
    if found.memory > 0 {
        lines.push(format!(
            "{} GB {}",
            found.gigabytes(),
            say(lang, "ownMemory")
        ));
    }
    if let Some([w, h]) = display {
        lines.push(format!(
            "{}: {w:.0} × {h:.0}, {rate} Hz",
            say(lang, "ownDisplay")
        ));
    }
    lines.retain(|line| !line.is_empty());
    lines.join("\n")
}

impl App {
    fn picks(&self) -> Picks {
        let settings = self.settings.borrow();
        Picks {
            motion: read_motion(settings.performance()),
            eyes: settings.flag("eyeTrackingEnabled"),
            rests: settings.flag("lowPowerIdleMode"),
        }
    }

    /// Reads it once, off the main thread, and shows the page again.
    fn ask_computer(&self) {
        if self.computer.asked.replace(true) {
            return;
        }
        let remote = self.remote();
        std::thread::spawn(move || {
            let found = Hardware::read();
            with_app(remote, move |app| {
                app.computer.found.replace(Some(found));
                app.refresh_settings();
            });
        });
    }

    pub(super) fn performance_page(&self, lang: Lang) -> Page {
        self.ask_computer();
        let mut picks = self.picks();
        let mut targets = Vec::new();
        let mut row = |target, label: &str, description: String, input| {
            targets.push(target);
            PageRow {
                id: targets.len() - 1,
                label: label.to_owned(),
                description,
                input,
                enabled: true,
            }
        };
        let explained = |key: &str| say(lang, &format!("{key}Desc"));
        let rate = refresh_rate(self.mtm);

        let mut sections = Vec::new();
        if let Some(found) = &*self.computer.found.borrow() {
            let display = screens(self.mtm).first().map(|(all, _)| [all.w, all.h]);
            let input = Input::Picture {
                svg: icon(found.system).into(),
                side: 72.0,
                text: about(lang, found, display, rate),
            };
            sections.push(PageSection {
                title: say(lang, "ownComputer"),
                rows: vec![row(Target::Nothing, &found.model, String::new(), input)],
            });
        }

        let at = profile_of(picks);
        let mut options: Vec<_> = PROFILES.map(|key| say(lang, key)).into();
        if at.is_none() {
            options.push(say(lang, "ownProfileCustom"));
        }
        let shown = at.map_or("ownProfileCustom", |at| PROFILES[at]);
        let mut rows = vec![row(
            Target::Performance(PerformanceRow::Profile),
            &say(lang, "ownProfile"),
            explained(shown),
            Input::Choice {
                options,
                picked: at.unwrap_or(PROFILES.len()),
            },
        )];
        if reduce_motion() {
            let words = Input::Note(say(lang, "ownReduceMotion"));
            rows.push(row(Target::Nothing, "", String::new(), words));
        }
        sections.push(PageSection {
            title: say(lang, "ownProfiles"),
            rows,
        });

        let paces = |choices: &[Pace], picked: Pace| Input::Choice {
            options: (choices.iter())
                .map(|pace| match pace {
                    Pace::Still => say(lang, "ownFramesStill"),
                    Pace::PerSecond(times) => times.to_string(),
                    Pace::Display => format!("{} ({rate})", say(lang, "ownFramesMost")),
                })
                .collect(),
            picked: (choices.iter().position(|pace| *pace == picked)).unwrap_or(0),
        };
        sections.push(PageSection {
            title: say(lang, "ownFrames"),
            rows: vec![
                row(
                    Target::Performance(PerformanceRow::Pet),
                    &say(lang, "ownPetFrames"),
                    explained("ownPetFrames"),
                    paces(&PET_PACES, picks.motion.pet),
                ),
                row(
                    Target::Performance(PerformanceRow::Screens),
                    &say(lang, "ownScreenFrames"),
                    explained("ownScreenFrames"),
                    paces(&SCREEN_PACES, picks.motion.screens),
                ),
            ],
        });

        let mut rows = Vec::new();
        for (at, (_, key, part)) in MOVES.into_iter().enumerate() {
            rows.push(row(
                Target::Performance(PerformanceRow::Move(at)),
                &say(lang, key),
                explained(key),
                Input::Switch(*part(&mut picks.motion)),
            ));
        }
        for (what, key, on) in [
            (PerformanceRow::Eyes, "rowEyeTracking", picks.eyes),
            (PerformanceRow::Rests, "ownRests", picks.rests),
            (
                PerformanceRow::Tantrums,
                "ownTantrums",
                self.settings.borrow().tantrums(),
            ),
        ] {
            rows.push(row(
                Target::Performance(what),
                &say(lang, key),
                explained(key),
                Input::Switch(on),
            ));
        }
        sections.push(PageSection {
            title: say(lang, "ownAnimations"),
            rows,
        });

        self.settings_rows.replace(targets);
        Page {
            title: say(lang, "ownPerformance"),
            subtitle: say(lang, "ownPerformanceDesc"),
            sections,
            ..Page::default()
        }
    }

    pub(super) fn performance_changed(&self, row: PerformanceRow, change: Change) {
        let mut picks = self.picks();
        match (row, change) {
            (PerformanceRow::Profile, Change::Pick(at)) if at < PROFILES.len() => {
                picks = profile(at);
            }
            (PerformanceRow::Pet, Change::Pick(at)) if at < PET_PACES.len() => {
                picks.motion.pet = PET_PACES[at];
            }
            (PerformanceRow::Screens, Change::Pick(at)) if at < SCREEN_PACES.len() => {
                picks.motion.screens = SCREEN_PACES[at];
            }
            (PerformanceRow::Move(at), Change::Flag(on)) if at < MOVES.len() => {
                *(MOVES[at].2)(&mut picks.motion) = on;
            }
            (PerformanceRow::Eyes, Change::Flag(on)) => picks.eyes = on,
            (PerformanceRow::Rests, Change::Flag(on)) => picks.rests = on,
            (PerformanceRow::Tantrums, Change::Flag(on)) => {
                let saved = self.settings.borrow_mut().set_tantrums(on);
                self.explain_unsaved(saved);
                return;
            }
            _ => return,
        }
        let before = self.picks();
        if picks.motion != before.motion {
            let saved = (self.settings.borrow_mut()).set_performance(saved_motion(picks.motion));
            if !self.explain_unsaved(saved) {
                return;
            }
            set_motion(picks.motion);
            self.pet.follow_motion();
            self.companions_follow_motion();
            self.update_hud();
        }
        if picks.eyes != before.eyes {
            self.change_setting("eyeTrackingEnabled", picks.eyes.into());
        }
        if picks.rests != before.rests {
            self.change_setting("lowPowerIdleMode", picks.rests.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform::hardware::System;
    use serde_json::json;

    #[test]
    fn the_app_comes_balanced_and_each_profile_is_another() {
        let defaults = settings::defaults();
        let picks = Picks {
            motion: read_motion(None),
            eyes: defaults["eyeTrackingEnabled"] == true,
            rests: defaults["lowPowerIdleMode"] == true,
        };
        assert_eq!(profile_of(picks), Some(2));
        for at in 0..PROFILES.len() {
            assert_eq!(profile_of(profile(at)), Some(at));
        }
        let mut other = picks;
        other.motion.landing = false;
        assert_eq!(profile_of(other), None);
    }

    #[test]
    fn what_is_saved_is_read_back_and_nonsense_is_not() {
        for at in 0..PROFILES.len() {
            let motion = profile(at).motion;
            assert_eq!(read_motion(Some(&saved_motion(motion))), motion);
        }
        let nonsense = json!({"pet": 9000, "screens": null, "landing": "yes", "rings": false});
        let read = read_motion(Some(&nonsense));
        let expected = Motion {
            rings: false,
            ..Motion::default()
        };
        assert_eq!(read, expected);
        assert_eq!(read_motion(Some(&json!("potato"))), Motion::default());
    }

    #[test]
    fn a_potato_has_nothing_that_moves() {
        let mut motion = profile(0).motion;
        assert_eq!(motion.pet, Pace::Still);
        assert!(MOVES.iter().all(|(_, _, part)| !*part(&mut motion)));
    }

    #[test]
    fn a_computer_that_tells_little_gets_few_lines() {
        let mut found = Hardware {
            system: System::Mac,
            model: String::new(),
            os: "macOS 27".into(),
            chip: "Apple M1".into(),
            cores: 8,
            kinds: Some([4, 4]),
            memory: 8 << 30,
        };
        let whole = about(Lang::Portuguese, &found, Some([1440.0, 900.0]), 60);
        assert_eq!(
            whole,
            "macOS 27\nApple M1, 8 núcleos (4 rápidos, 4 econômicos)\n8 GB de memória\nTela: 1440 × 900, 60 Hz"
        );
        found = Hardware {
            chip: String::new(),
            cores: 0,
            kinds: None,
            memory: 0,
            ..found
        };
        assert_eq!(about(Lang::English, &found, None, 60), "macOS 27");
    }
}
