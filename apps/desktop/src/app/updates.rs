//! New versions of the app: asked for when it opens, every 12 hours and from *About*; installed
//! only after the owner reads the notes and says so.

use super::settings_window::{Target, say};
use super::{App, show_alert, with_app};
use crate::downloads::STOPPED;
use crate::updating;
use platform::native::{Confirm, Input, MainThreadMarker, PageRow, Timer, confirm};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use ui::Lang;
use updates::{RELEASES_PAGE, Release};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const FIRST: Duration = Duration::from_secs(3);
const EVERY: Duration = Duration::from_secs(12 * 60 * 60);
/// While something else is in the way of the notice.
const AGAIN: Duration = Duration::from_secs(60);
/// The rebuilt rows of a download show it in steps of this many percent.
const STEP: u64 = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Unknown,
    Checking,
    Newest,
    /// `found` can be installed.
    Found,
    Downloading(u64),
    Installing,
    Failed(String),
}

/// What the button of the row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Offer {
    Check,
    Install,
    Cancel,
    Nothing,
}

pub(super) struct Updates {
    timer: Timer,
    /// Where the packaged app is.
    target: Option<PathBuf>,
    stage: RefCell<Stage>,
    found: RefCell<Option<Release>>,
    stop: RefCell<Arc<AtomicBool>>,
    /// The notice waits for its turn.
    waits: Cell<bool>,
    asking: Cell<bool>,
}

impl Updates {
    pub fn new(mtm: MainThreadMarker, on_time: impl Fn() + 'static) -> Self {
        Self {
            timer: Timer::new(mtm, on_time),
            target: updating::installed(),
            stage: RefCell::default(),
            found: RefCell::default(),
            stop: RefCell::default(),
            waits: Cell::default(),
            asking: Cell::default(),
        }
    }
}

/// The state in words, and what the button does.
fn offer(lang: Lang, stage: &Stage, found: Option<&Release>) -> (String, Offer) {
    let version = |key: &str, version: &str| say(lang, key).replace("{version}", version);
    let installable = found.filter(|release| release.package.is_some());
    match stage {
        Stage::Unknown => (say(lang, "ownUpdateUnknown"), Offer::Check),
        Stage::Checking => (say(lang, "ownUpdateChecking"), Offer::Nothing),
        Stage::Newest => (version("ownUpdateNewest", VERSION), Offer::Check),
        Stage::Found => match (installable, found) {
            (Some(release), _) => (version("ownUpdateFound", &release.version), Offer::Install),
            (None, Some(release)) => {
                let line = version("ownUpdateNotHere", &release.version);
                (format!("{line}\n{RELEASES_PAGE}"), Offer::Check)
            }
            (None, None) => (say(lang, "ownUpdateUnknown"), Offer::Check),
        },
        Stage::Downloading(percent) => {
            let line = say(lang, "ownUpdateDownloading").replace("{percent}", &percent.to_string());
            (line, Offer::Cancel)
        }
        Stage::Installing => (say(lang, "ownUpdateInstalling"), Offer::Nothing),
        Stage::Failed(why) => {
            let line = say(lang, "ownUpdateFailed").replace("{problem}", why);
            let next = installable.map_or(Offer::Check, |_| Offer::Install);
            (line, next)
        }
    }
}

fn notes(lang: Lang, release: &Release) -> String {
    let lang = match lang {
        Lang::English => updates::Lang::English,
        Lang::Portuguese => updates::Lang::Portuguese,
    };
    release.notes(lang).to_owned()
}

impl App {
    /// The rows of *About* over its settings.
    pub(super) fn update_rows(&self, lang: Lang, targets: &mut Vec<Target>) -> Vec<PageRow> {
        let mut rows = Vec::new();
        let mut add = |target, label: &str, description: String, input| {
            rows.push(PageRow {
                id: targets.len(),
                label: say(lang, label),
                description,
                input,
                enabled: true,
            });
            targets.push(target);
        };
        add(
            Target::Nothing,
            "ownVersion",
            String::new(),
            Input::Note(VERSION.into()),
        );
        if self.updates.target.is_none() {
            let page = Input::Note(RELEASES_PAGE.into());
            let why = say(lang, "ownUpdateNotPackaged");
            add(Target::Nothing, "ownUpdate", why, page);
            return rows;
        }
        let found = self.updates.found.borrow();
        let (line, what) = offer(lang, &self.updates.stage.borrow(), found.as_ref());
        let button = match what {
            Offer::Check => Input::Button(say(lang, "ownUpdateCheck")),
            Offer::Install => Input::Button(say(lang, "ownUpdateNow")),
            Offer::Cancel => Input::Button(say(lang, "ownCancel")),
            Offer::Nothing => Input::Note(String::new()),
        };
        add(Target::Update, "ownUpdate", line, button);
        if let Some(release) = &*found {
            let words = notes(lang, release);
            add(
                Target::Nothing,
                "ownUpdateNotes",
                String::new(),
                Input::Note(words),
            );
        }
        rows
    }

    /// After the app opened.
    pub(super) fn begin_updates(&self) {
        if self.updates.target.is_none() {
            return;
        }
        if let Some((version, why)) = updating::take_failure(&self.places.own()) {
            let lang = self.lang();
            let title = say(lang, "ownUpdateKept").replace("{version}", &version);
            show_alert(self.mtm, &title, &why);
            // Not offered again at once.
            self.update_stage(Stage::Failed(why));
            self.updates.timer.set(Some(EVERY));
        } else {
            self.updates.timer.set(Some(FIRST));
        }
    }

    /// The timer: the notice that waits, or a check.
    pub(super) fn updates_due(&self) {
        if self.updates.waits.get() {
            return self.tell_update();
        }
        self.updates.timer.set(Some(EVERY));
        if self.settings.borrow().flag("autoUpdateCheck") {
            self.check_updates(false);
        }
    }

    pub(super) fn update_pressed(&self) {
        let what = {
            let found = self.updates.found.borrow();
            offer(self.lang(), &self.updates.stage.borrow(), found.as_ref()).1
        };
        match what {
            Offer::Check => self.check_updates(true),
            Offer::Install => self.ask_to_update(false),
            Offer::Cancel => self.updates.stop.borrow().store(true, Ordering::Relaxed),
            Offer::Nothing => {}
        }
    }

    fn update_stage(&self, stage: Stage) {
        self.updates.stage.replace(stage);
        self.refresh_settings();
    }

    fn updating_now(&self) -> bool {
        let stage = self.updates.stage.borrow();
        matches!(
            *stage,
            Stage::Checking | Stage::Downloading(_) | Stage::Installing
        )
    }

    /// `asked` by the owner, who then hears of a problem too.
    fn check_updates(&self, asked: bool) {
        if self.updating_now() {
            return;
        }
        let before = self.updates.stage.replace(Stage::Checking);
        self.refresh_settings();
        let (folder, remote) = (self.places.own().join("updates"), self.remote());
        std::thread::spawn(move || {
            // What an earlier update left. The new version's half may still run from there for a
            // moment after it opened the app; then it goes the next time.
            let _ = std::fs::remove_dir_all(&folder);
            let mut fetcher = feed::fetcher(Duration::from_secs(30), Arc::default(), |_| ());
            let platform = updates::here();
            let result = updates::check(&mut *fetcher, &folder, &feed::key(), VERSION, platform);
            with_app(remote, move |app| match result {
                Ok(None) => {
                    app.updates.found.take();
                    app.update_stage(Stage::Newest);
                }
                Ok(Some(release)) => {
                    let dismissed = app.settings.borrow().get("dismissedUpdateVersions")
                        [&release.version]
                        .as_bool();
                    let tell = !asked && release.package.is_some() && dismissed != Some(true);
                    app.updates.found.replace(Some(release));
                    app.update_stage(Stage::Found);
                    if tell {
                        app.tell_update();
                    }
                }
                Err(problem) => {
                    eprintln!("clawd-native: updates: {problem}");
                    app.update_stage(if asked {
                        Stage::Failed(problem)
                    } else {
                        before
                    });
                }
            });
        });
    }

    /// The notice, unless the owner is not to be disturbed: then a little later.
    fn tell_update(&self) {
        let busy = self.asleep.get() || self.meeting.get().is_on() || self.guide_is_open();
        self.updates.waits.set(busy);
        self.updates
            .timer
            .set(Some(if busy { AGAIN } else { EVERY }));
        let still = matches!(*self.updates.stage.borrow(), Stage::Found);
        if !busy && still {
            self.ask_to_update(true);
        }
    }

    fn ask_to_update(&self, by_itself: bool) {
        let Some(release) = self.updates.found.borrow().clone() else {
            return;
        };
        if self.updates.asking.replace(true) {
            return;
        }
        let lang = self.lang();
        let size = (release.package.as_ref()).map_or(0, |it| it.bytes.div_ceil(1024 * 1024));
        let why = (say(lang, "ownUpdateWhy").replace("{version}", VERSION))
            .replace("{size}", &size.to_string());
        let question = Confirm {
            title: say(lang, "ownUpdateFound").replace("{version}", &release.version),
            text: format!("{}\n\n{why}", notes(lang, &release)),
            confirm: say(lang, "ownUpdateNow"),
            cancel: say(lang, "ownUpdateLater"),
            checkbox: if by_itself {
                say(lang, "ownUpdateSkip")
            } else {
                String::new()
            },
        };
        let weak = self.this.clone();
        confirm(self.mtm, question, move |confirmed, skip| {
            let Some(app) = weak.upgrade() else { return };
            app.updates.asking.set(false);
            if confirmed {
                app.install_update(release);
            } else if skip {
                // Only the last one matters: an older one is never offered again.
                app.save_setting("dismissedUpdateVersions", json!({release.version: true}));
            }
        });
    }

    fn install_update(&self, release: Release) {
        let Some(target) = self.updates.target.clone().filter(|_| !self.updating_now()) else {
            return;
        };
        if !updating::can_change(&target) {
            let why = say(self.lang(), "ownUpdateReadOnly");
            show_alert(self.mtm, &say(self.lang(), "ownUpdate"), &why);
            return self.update_stage(Stage::Failed(why));
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.updates.stop.replace(stop.clone());
        self.update_stage(Stage::Downloading(0));
        let (own, remote) = (self.places.own(), self.remote());
        std::thread::spawn(move || {
            let whole = release.package.as_ref().map_or(1, |package| package.bytes);
            let told = remote.clone();
            let mut last = 0;
            let progress = move |have: u64| {
                let percent = (have * 100 / whole).min(100) / STEP * STEP;
                if percent != last {
                    last = percent;
                    with_app(told.clone(), move |app| {
                        app.update_stage(Stage::Downloading(percent));
                    });
                }
            };
            // As long as a slow connection takes; one that stopped is given up on sooner.
            let limit = Duration::from_secs(2 * 60 * 60);
            let mut fetcher = feed::fetcher(limit, stop.clone(), progress);
            let folder = own.join("updates");
            let staged = folder.join(format!("{}-{}", release.version, extras::js::random_hex(4)));
            let result = updates::download(&mut *fetcher, &release, &folder).and_then(|package| {
                if stop.load(Ordering::Relaxed) {
                    return Err(STOPPED.to_owned());
                }
                with_app(remote.clone(), |app| app.update_stage(Stage::Installing));
                let program = updating::stage(&package, &staged);
                let _ = std::fs::remove_file(&package);
                program
            });
            with_app(remote, move |app| {
                let result = result.and_then(|program| {
                    updating::hand_over(&program, &target, &own).map_err(|error| error.to_string())
                });
                match result {
                    // Requests that wait go back to their agents, as whenever the app ends.
                    Ok(()) => app.quit(),
                    Err(problem) => {
                        let _ = std::fs::remove_dir_all(&staged);
                        app.update_stage(if problem == STOPPED {
                            Stage::Found
                        } else {
                            Stage::Failed(problem)
                        });
                    }
                }
            });
        });
    }
}

/// Where releases come from, and whose signature they must have.
#[cfg(not(feature = "test-updates"))]
mod feed {
    use crate::downloads::Curl;
    use extras::catalog::Fetcher;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    pub fn key() -> [u8; 32] {
        updates::key()
    }

    pub fn fetcher(
        limit: Duration,
        stop: Arc<AtomicBool>,
        progress: impl FnMut(u64) + Send + 'static,
    ) -> Box<dyn Fetcher> {
        Box::new(Curl::new(limit).watched(stop, Box::new(progress)))
    }
}

/// For trying an update without publishing one: the files and the key are in the folder of
/// `CLAWD_TEST_RELEASE`. Never in a published build.
#[cfg(feature = "test-updates")]
mod feed {
    use crate::downloads::STOPPED;
    use extras::catalog::{Fetched, Fetcher};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    fn folder() -> PathBuf {
        std::env::var_os("CLAWD_TEST_RELEASE").map_or_else(PathBuf::new, PathBuf::from)
    }

    pub fn key() -> [u8; 32] {
        let hex = std::fs::read_to_string(folder().join("public")).unwrap_or_default();
        let digits = |at: usize| hex.get(at * 2..at * 2 + 2).unwrap_or("0");
        std::array::from_fn(|at| u8::from_str_radix(digits(at), 16).unwrap_or(0))
    }

    struct Copied(Arc<AtomicBool>, Box<dyn FnMut(u64) + Send>);

    impl Fetcher for Copied {
        fn get(&mut self, url: &str, _: u64, out: &Path) -> Result<Fetched, String> {
            let name = url.rsplit('/').next().unwrap_or_default();
            let bytes = std::fs::read(folder().join(name)).map_err(|error| error.to_string())?;
            // Slowly, so that it can be seen and stopped.
            for part in (1..=10).filter(|_| bytes.len() > 1024 * 1024) {
                std::thread::sleep(Duration::from_millis(300));
                if self.0.load(Ordering::Relaxed) {
                    return Err(STOPPED.into());
                }
                (self.1)(bytes.len() as u64 * part / 10);
            }
            std::fs::write(out, bytes).map_err(|error| error.to_string())?;
            Ok(Fetched::Body)
        }
    }

    pub fn fetcher(
        _: Duration,
        stop: Arc<AtomicBool>,
        progress: impl FnMut(u64) + Send + 'static,
    ) -> Box<dyn Fetcher> {
        Box::new(Copied(stop, Box::new(progress)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stage_says_what_it_is_and_what_can_be_done() {
        let what = |stage: &Stage| offer(Lang::English, stage, None);
        assert_eq!(what(&Stage::Unknown).1, Offer::Check);
        assert_eq!(what(&Stage::Checking).1, Offer::Nothing);
        assert_eq!(what(&Stage::Downloading(35)).1, Offer::Cancel);
        assert!(what(&Stage::Downloading(35)).0.contains("35%"));
        assert_eq!(what(&Stage::Installing).1, Offer::Nothing);
        assert!(what(&Stage::Newest).0.contains(VERSION));
        // Without a release there is only looking again.
        let (line, next) = what(&Stage::Failed("no route".into()));
        assert!(line.contains("no route") && next == Offer::Check);
        for lang in [Lang::English, Lang::Portuguese] {
            let (line, _) = offer(lang, &Stage::Unknown, None);
            assert!(!line.is_empty() && !line.starts_with("own"));
        }
    }
}
