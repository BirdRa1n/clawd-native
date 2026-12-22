//! The official themes of the Theme tab (`src/official-theme-*.js` of clawd-on-desk) and the
//! Codex pets: the ones of a `clawd://import-pet` link, of a `.zip`, and of `~/.codex/pets`.
//! Nothing is downloaded before the owner asks for it, except the preferred pet: on the first run
//! of a copy that did not bring it, which the guide shows and can stop, and a newer version of it
//! when the guide ends. The list of themes, a small file on GitHub, is asked for once, when the
//! tab is opened, and at the end of the guide.

use super::settings_window::say;
use super::{App, show_alert, with_app};
use crate::downloads::{Curl, STOPPED, fetch_catalog, fetch_pet, now_iso};
use crate::themes::PREFERRED;
use extras::catalog::{self, Installed};
use extras::codex_pet::{self, Parcel};
use platform::native::{Confirm, choose_file, confirm, move_to_trash};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use ui::Lang;

/// The version of clawd-on-desk this app follows: what a theme asks for is compared with it.
const FOLLOWED: &str = "1.7.0";
/// The rebuilt rows of a download show it in steps of this many percent.
const STEP: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Downloading(u64),
    Installing,
}

struct Job {
    stop: Arc<AtomicBool>,
    stage: Stage,
}

/// What the tab knows of the official themes.
#[derive(Default)]
pub(super) struct Official {
    /// The saved list, or the one that comes with the app.
    list: Option<Value>,
    asked: bool,
    /// GitHub did not answer.
    away: bool,
    jobs: HashMap<String, Job>,
    failed: HashMap<String, String>,
    /// The IDs of the rows, in their order.
    shown: Vec<String>,
}

/// What the button of a theme's row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Offer {
    Download,
    Retry,
    Cancel,
    Uninstall,
    Nothing,
}

pub(super) struct OfficialRow {
    pub name: String,
    pub description: String,
    pub button: Option<String>,
}

fn text_of(value: &Value) -> &str {
    (value.as_str().or_else(|| value["en"].as_str())).unwrap_or_default()
}

/// The line that says how a theme is, and its button.
fn offer(
    lang: Lang,
    entry: &Value,
    installed: Option<&Installed>,
    taken: bool,
    job: Option<Stage>,
    failed: Option<&str>,
) -> (String, Offer) {
    let version = |words: &str, version: &str| say(lang, words).replace("{version}", version);
    match job {
        Some(Stage::Downloading(percent)) => {
            let line = say(lang, "ownThemeDownloading").replace("{percent}", &percent.to_string());
            return (line, Offer::Cancel);
        }
        Some(Stage::Installing) => return (say(lang, "themeOfficialInstalling"), Offer::Nothing),
        None => {}
    }
    if installed.is_none() {
        if taken {
            return (say(lang, "themeOfficialConflict"), Offer::Nothing);
        }
        if !catalog::may_be_used_here(entry) {
            return (say(lang, "ownThemeNotHere"), Offer::Nothing);
        }
    }
    let state = catalog::state(Some(entry), installed, FOLLOWED);
    let mine = installed.map_or("", |installed| installed.version.as_str());
    let newest = entry["version"].as_str().unwrap_or_default();
    match state["state"].as_str() {
        Some("installed") => (version("ownThemeInstalled", mine), Offer::Uninstall),
        Some("update-available") => (version("ownThemeUpdate", newest), Offer::Uninstall),
        Some("repair-required") => (say(lang, "themeOfficialRepairRequired"), Offer::Uninstall),
        Some("update-app") if installed.is_some() => {
            (version("ownThemeInstalled", mine), Offer::Uninstall)
        }
        Some("update-app") => {
            let needs = entry["minAppVersion"].as_str().unwrap_or_default();
            (version("ownThemeNeedsApp", needs), Offer::Nothing)
        }
        _ => match failed {
            Some(why) => {
                let line = say(lang, "ownThemeFailed").replace("{problem}", why);
                (line, Offer::Retry)
            }
            None => (String::new(), Offer::Download),
        },
    }
}

/// Whether the guide's end gets this theme again: a newer version, or one that the network failed
/// to bring. One the owner stopped or took away stays so.
fn is_worth_getting(entry: &Value, mine: Option<&Installed>, taken: bool, failed: bool) -> bool {
    match catalog::state(Some(entry), mine, FOLLOWED)["state"].as_str() {
        Some("update-available" | "repair-required") => true,
        Some("available") => failed && !taken,
        _ => false,
    }
}

fn megabytes(entry: &Value) -> u64 {
    let bytes = entry["archive"]["bytes"].as_u64().unwrap_or(0);
    bytes.div_ceil(1024 * 1024)
}

/// Its name, what is said of it, and what its button does.
fn row_of(
    lang: Lang,
    entry: &Value,
    installed: Option<&Installed>,
    taken: bool,
    job: Option<Stage>,
    failed: Option<&str>,
) -> OfficialRow {
    let (kind, author) = catalog::attribution(entry).unwrap_or_default();
    let (status, what) = offer(lang, entry, installed, taken, job, failed);
    let button = match what {
        Offer::Download => {
            let size = megabytes(entry).to_string();
            Some(say(lang, "ownThemeDownload").replace("{size}", &size))
        }
        Offer::Retry => Some(say(lang, "themeOfficialRetry")),
        Offer::Cancel => Some(say(lang, "themeOfficialCancel")),
        Offer::Uninstall => Some(say(lang, "themeOfficialUninstall")),
        Offer::Nothing => None,
    };
    let kind = say(
        lang,
        match kind.as_str() {
            "community" => "themeBadgeCommunity",
            _ => "themeBadgeOfficial",
        },
    );
    let author = author.map(|author| say(lang, "ownThemeAuthor").replace("{author}", &author));
    let license = format!(
        "{} {}",
        entry["license"]["spdx"].as_str().unwrap_or_default(),
        text_of(&entry["license"]["notice"])
    );
    let lines = [
        text_of(&entry["description"]).to_owned(),
        author.unwrap_or_default(),
        license.trim().to_owned(),
        status,
    ];
    let lines: Vec<String> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    OfficialRow {
        name: format!("{} · {kind}", text_of(&entry["name"])),
        description: lines.join("\n"),
        button,
    }
}

impl App {
    /// The rows of the official themes, and what is said over them when GitHub is away.
    pub(super) fn official_rows(&self, lang: Lang) -> (Vec<OfficialRow>, Option<String>) {
        self.ask_for_the_list();
        let mut official = self.official.borrow_mut();
        let installed: HashMap<String, Installed> = catalog::installed(&self.themes.folder)
            .into_iter()
            .collect();
        let list = official.list.clone().unwrap_or(Value::Null);
        let themes = list["themes"].as_array().cloned().unwrap_or_default();
        let mut rows = Vec::new();
        let mut shown = Vec::new();
        for entry in &themes {
            let id = entry["id"].as_str().unwrap_or_default();
            rows.push(row_of(
                lang,
                entry,
                installed.get(id),
                self.themes.folder.join(id).exists(),
                official.jobs.get(id).map(|job| job.stage),
                official.failed.get(id).map(String::as_str),
            ));
            shown.push(id.to_owned());
        }
        official.shown = shown;
        let away = (official.away).then(|| say(lang, "themeOfficialOfflineWithList"));
        (rows, away)
    }

    pub(super) fn has_theme(&self, id: &str) -> bool {
        self.themes.folder.join(id).exists()
    }

    /// The saved list, or the one that comes with the app. Nothing is asked of any server.
    fn read_the_list(&self) {
        let mut official = self.official.borrow_mut();
        if official.list.is_none() {
            let own = &self.places.own();
            official.list = catalog::read_cache(own).or_else(catalog::snapshot);
        }
    }

    fn entry_of(&self, id: &str) -> Option<Value> {
        self.read_the_list();
        let official = self.official.borrow();
        let themes = official.list.as_ref()?["themes"].as_array()?;
        themes.iter().find(|entry| entry["id"] == *id).cloned()
    }

    /// A theme of the list as a row of the guide: once it is here, only whose it is.
    pub(super) fn pet_offer(&self, lang: Lang, id: &str) -> Option<OfficialRow> {
        let entry = self.entry_of(id)?;
        let official = self.official.borrow();
        let job = official.jobs.get(id).map(|job| job.stage);
        let here = job.is_none() && self.has_theme(id);
        let failed = official.failed.get(id).map(String::as_str);
        let author = catalog::attribution(&entry)
            .ok()
            .and_then(|(_, author)| author);
        let license = entry["license"]["spdx"].as_str().unwrap_or_default();
        let from = say(lang, "ownGuidePetFrom")
            .replace("{author}", &author.unwrap_or_default())
            .replace("{license}", license);
        if here {
            return Some(OfficialRow {
                name: say(lang, "ownGuidePet"),
                description: from,
                button: None,
            });
        }
        let status = offer(lang, &entry, None, false, job, failed).0;
        let row = row_of(lang, &entry, None, false, job, failed);
        Some(OfficialRow {
            name: say(lang, "ownGuidePet"),
            description: format!("{from}\n{status}").trim().to_owned(),
            ..row
        })
    }

    pub(super) fn pet_offer_pressed(&self, id: &str) {
        let stop = self
            .official
            .borrow()
            .jobs
            .get(id)
            .map(|job| job.stop.clone());
        match stop {
            Some(stop) => stop.store(true, Ordering::Relaxed),
            None => self.download_pet(id),
        }
    }

    pub(super) fn download_pet(&self, id: &str) {
        let entry = self.entry_of(id).filter(catalog::may_be_used_here);
        if let Some(entry) = entry.filter(|_| !self.has_theme(id)) {
            self.download_official(id.to_owned(), entry);
        }
    }

    fn ask_for_the_list(&self) {
        self.read_the_list();
        let mut official = self.official.borrow_mut();
        if std::mem::replace(&mut official.asked, true) {
            return;
        }
        drop(official);
        self.fetch_the_list(|_| ());
    }

    /// At the end of the guide: a newer version of the preferred pet takes the place of the one
    /// that came with the app.
    pub(super) fn look_for_newer_pet(&self) {
        self.read_the_list();
        self.fetch_the_list(|app| app.renew_pet(PREFERRED));
    }

    fn renew_pet(&self, id: &str) {
        let installed = catalog::installed(&self.themes.folder);
        let mine = installed.iter().find(|(own, _)| own == id);
        let (busy, failed) = {
            let official = self.official.borrow();
            (
                official.jobs.contains_key(id),
                official.failed.contains_key(id),
            )
        };
        let entry = self.entry_of(id).filter(catalog::may_be_used_here);
        let Some(entry) = entry.filter(|_| !busy) else {
            return;
        };
        if is_worth_getting(&entry, mine.map(|(_, it)| it), self.has_theme(id), failed) {
            self.download_official(id.to_owned(), entry);
        }
    }

    /// Asks GitHub for the list. `then` runs after an answer, or without one.
    fn fetch_the_list(&self, then: impl FnOnce(&App) + Send + 'static) {
        let official = self.official.borrow();
        let known = official.list.as_ref();
        let known = known.and_then(|list| list["catalogVersion"].as_i64());
        let (own, remote) = (self.places.own(), self.remote());
        std::thread::spawn(move || {
            let mut curl = Curl::new(Duration::from_secs(30));
            let result = fetch_catalog(&mut curl, &own, known, &now_iso());
            with_app(remote, move |app| {
                {
                    let mut official = app.official.borrow_mut();
                    official.away = result.is_err();
                    match result {
                        Ok(list) => official.list = Some(list),
                        Err(problem) => eprintln!("clawd-native: official themes: {problem}"),
                    }
                }
                app.refresh_settings();
                then(app);
            });
        });
    }

    pub(super) fn refresh_official(&self) {
        self.official.borrow_mut().asked = false;
        self.refresh_settings();
    }

    pub(super) fn official_pressed(&self, at: usize) {
        let found = {
            let official = self.official.borrow();
            let Some(id) = official.shown.get(at).cloned() else {
                return;
            };
            let themes = official
                .list
                .as_ref()
                .and_then(|list| list["themes"].as_array());
            let mut themes = themes.into_iter().flatten();
            let entry = themes.find(|entry| entry["id"] == *id).cloned();
            let stop = official.jobs.get(&id).map(|job| job.stop.clone());
            entry.map(|entry| (id, entry, stop))
        };
        let Some((id, entry, stop)) = found else {
            return;
        };
        if let Some(stop) = stop {
            stop.store(true, Ordering::Relaxed);
            return;
        }
        let folder = self.themes.folder.join(&id);
        if catalog::read_marker(&folder).is_some() {
            self.ask_first(
                "ownUninstallTheme",
                "ownUninstallThemeDesc",
                "themeOfficialUninstall",
                move |app| app.uninstall_official(&id),
            );
        } else if !folder.exists() && catalog::may_be_used_here(&entry) {
            self.download_official(id, entry);
        }
    }

    fn download_official(&self, id: String, entry: Value) {
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut official = self.official.borrow_mut();
            official.failed.remove(&id);
            let job = Job {
                stop: stop.clone(),
                stage: Stage::Downloading(0),
            };
            official.jobs.insert(id.clone(), job);
        }
        let (own, themes, remote) = (self.places.own(), self.themes.folder.clone(), self.remote());
        std::thread::spawn(move || {
            let whole = entry["archive"]["bytes"].as_u64().unwrap_or(1).max(1);
            let (told, name) = (remote.clone(), id.clone());
            let mut last = 0;
            let progress = Box::new(move |have: u64| {
                let percent = (have * 100 / whole).min(100) / STEP * STEP;
                if percent != last {
                    last = percent;
                    let id = name.clone();
                    let stage = Stage::Downloading(percent);
                    with_app(told.clone(), move |app| app.official_stage(&id, stage));
                }
            });
            // As long as a slow connection takes; one that stopped is given up on sooner.
            let limit = Duration::from_secs(2 * 60 * 60);
            let mut curl = Curl::new(limit).watched(stop.clone(), progress);
            let result = catalog::download(&mut curl, &entry, &own.join("downloads"));
            let result = result.and_then(|archive| {
                let result = if stop.load(Ordering::Relaxed) {
                    Err(STOPPED.to_owned())
                } else {
                    let name = id.clone();
                    with_app(remote.clone(), move |app| {
                        app.official_stage(&name, Stage::Installing);
                    });
                    catalog::install(&archive, &entry, &themes, &now_iso())
                };
                let _ = std::fs::remove_file(&archive);
                result
            });
            with_app(remote, move |app| {
                {
                    let mut official = app.official.borrow_mut();
                    official.jobs.remove(&id);
                    if let Err(problem) = result.as_ref()
                        && problem != STOPPED
                    {
                        official.failed.insert(id.clone(), problem.clone());
                    }
                }
                let none_chosen = app.settings.borrow().theme().is_none();
                let in_use = *app.wanted.borrow() == id;
                if result.is_ok() && id == PREFERRED && none_chosen {
                    app.use_theme(id, true);
                } else if result.is_ok() && in_use {
                    // A newer version of the pet that is on the screen.
                    app.use_theme(id, false);
                }
                app.refresh_settings();
            });
        });
        self.refresh_settings();
    }

    fn official_stage(&self, id: &str, stage: Stage) {
        if let Some(job) = self.official.borrow_mut().jobs.get_mut(id) {
            job.stage = stage;
        }
        self.refresh_settings();
    }

    fn uninstall_official(&self, id: &str) {
        if !self.leave_theme(id) {
            return;
        }
        match catalog::uninstall(&self.themes.folder, id) {
            Ok(()) => {
                let forgotten = self.settings.borrow_mut().forget_theme(id);
                self.explain_unsaved(forgotten);
            }
            Err(problem) => {
                show_alert(self.mtm, &say(self.lang(), "ownThemeNotRemoved"), &problem);
            }
        }
    }

    // ── Codex pets ──

    fn pets_folder(&self) -> PathBuf {
        self.places.home.join(".codex").join("pets")
    }

    pub(super) fn open_pets_folder(&self) {
        self.open_folder(&self.pets_folder());
    }

    /// Makes the themes of `~/.codex/pets` again.
    pub(super) fn sync_pets(&self) {
        let (pets, themes, remote) = (
            self.pets_folder(),
            self.themes.folder.clone(),
            self.remote(),
        );
        let active = self.pet.theme();
        std::thread::spawn(move || {
            let summary = codex_pet::sync(&pets, &themes, Some(&active));
            with_app(remote, move |app| {
                let problems = summary.problems.iter().map(|(folder, problems)| {
                    let name = folder.file_name().unwrap_or_default().to_string_lossy();
                    format!("{name}: {}", problems.join("; "))
                });
                let problems: Vec<String> = problems.collect();
                if !problems.is_empty() {
                    let title = say(app.lang(), "ownPetsProblems");
                    show_alert(app.mtm, &title, &problems.join("\n"));
                }
                app.use_theme(active, false);
            });
        });
    }

    pub(super) fn import_pet_zip(&self) {
        let remote = self.remote();
        let title = say(self.lang(), "themeImportPetZip");
        choose_file(self.mtm, &title, &["zip"], move |zip| {
            std::thread::spawn(move || {
                let size = std::fs::metadata(&zip).map_or(u64::MAX, |file| file.len());
                let parcel = if size > codex_pet::MAX_ZIP_BYTES {
                    let most = codex_pet::MAX_ZIP_BYTES;
                    Err(format!("zip package exceeds {most} bytes"))
                } else {
                    (std::fs::read(&zip).map_err(|error| error.to_string()))
                        .and_then(|bytes| Parcel::from_zip(&bytes))
                };
                with_app(remote, move |app| app.pet_read(parcel));
            });
        });
    }

    /// A `clawd://` address was opened. A page can open one, so nothing is asked of any server
    /// before the owner says yes, seeing where the pet comes from.
    pub(super) fn open_link(&self, link: &str) {
        let from = match codex_pet::parse_import_link(link) {
            Ok(from) => from,
            Err(problem) => return self.pet_failed(&problem),
        };
        let lang = self.lang();
        let question = Confirm {
            title: say(lang, "ownPetFrom").replace("{host}", &from.host),
            text: format!("{}\n\n{}", say(lang, "ownPetFromDesc"), from.url),
            checkbox: String::new(),
            confirm: say(lang, "ownPetImport"),
            cancel: say(lang, "ownCancel"),
        };
        let weak = self.this.clone();
        confirm(self.mtm, question, move |confirmed, _| {
            let Some(app) = weak.upgrade().filter(|_| confirmed) else {
                return;
            };
            let (folder, remote) = (app.places.own().join("downloads"), app.remote());
            std::thread::spawn(move || {
                let parcel = fetch_pet(&from, &folder);
                with_app(remote, move |app| app.pet_read(parcel));
            });
        });
    }

    fn pet_failed(&self, problem: &str) {
        show_alert(self.mtm, &say(self.lang(), "ownPetFailed"), problem);
    }

    /// One of the same name is replaced only if the owner says so.
    fn pet_read(&self, parcel: Result<Parcel, String>) {
        let parcel = match parcel {
            Ok(parcel) => parcel,
            Err(problem) => return self.pet_failed(&problem),
        };
        if !parcel.is_installed(&self.pets_folder()) {
            return self.install_pet(parcel, false);
        }
        let lang = self.lang();
        let question = Confirm {
            title: say(lang, "ownPetReplace").replace("{name}", parcel.name()),
            text: say(lang, "ownPetReplaceDesc"),
            checkbox: String::new(),
            confirm: say(lang, "ownPetImport"),
            cancel: say(lang, "ownCancel"),
        };
        let weak = self.this.clone();
        confirm(self.mtm, question, move |confirmed, _| {
            if let Some(app) = weak.upgrade().filter(|_| confirmed) {
                app.install_pet(parcel, true);
            }
        });
    }

    fn install_pet(&self, parcel: Parcel, replace: bool) {
        let (pets, themes, remote) = (
            self.pets_folder(),
            self.themes.folder.clone(),
            self.remote(),
        );
        std::thread::spawn(move || {
            let made = (parcel.install(&pets, replace))
                .and_then(|folder| {
                    codex_pet::validate(&folder).map_err(|problems| problems.join("; "))
                })
                .and_then(|package| {
                    std::fs::create_dir_all(&themes).map_err(|error| error.to_string())?;
                    codex_pet::materialize(&package, &themes)
                });
            with_app(remote, move |app| match made {
                Ok((theme, _)) => app.use_theme(theme, true),
                Err(problem) => app.pet_failed(&problem),
            });
        });
    }

    /// The package a theme was made of goes to the Trash with it, or the theme would come back.
    pub(super) fn package_of_theme(&self, id: &str) -> Option<PathBuf> {
        let marker = codex_pet::read_marker(&self.themes.folder.join(id))?;
        codex_pet::package_of(&marker, &self.pets_folder())
    }

    pub(super) fn trash_package(&self, package: &std::path::Path) {
        self.explain_unsaved(move_to_trash(package));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry() -> Value {
        json!({
            "id": "x", "version": "1.2.0", "minAppVersion": "1.0.0",
            "license": {"spdx": "CC-BY-NC-SA-4.0"}, "archive": {"bytes": 3 * 1024 * 1024 + 1},
        })
    }

    fn have(version: &str, repair_required: bool) -> Installed {
        Installed {
            version: version.into(),
            repair_required,
        }
    }

    #[test]
    fn each_theme_offers_only_what_can_be_done_with_it() {
        let lang = Lang::English;
        let entry = entry();
        let ask = |installed: Option<&Installed>, taken, job, failed| {
            offer(lang, &entry, installed, taken, job, failed)
        };
        assert_eq!(
            ask(None, false, None, None),
            (String::new(), Offer::Download)
        );
        assert_eq!(megabytes(&entry), 4);
        assert_eq!(ask(None, true, None, None).1, Offer::Nothing);
        let (line, what) = ask(None, false, None, Some("HTTP 404"));
        assert!(line.contains("HTTP 404") && what == Offer::Retry);
        let (line, what) = ask(None, false, Some(Stage::Downloading(40)), None);
        assert!(line.contains("40%") && what == Offer::Cancel);
        assert_eq!(
            ask(None, true, Some(Stage::Installing), None).1,
            Offer::Nothing
        );
        let (line, what) = ask(Some(&have("1.2.0", false)), true, None, None);
        assert!(line.contains("1.2.0") && what == Offer::Uninstall);
        let (line, _) = ask(Some(&have("1.0.0", false)), true, None, None);
        assert!(line.contains("1.2.0"));
        assert_eq!(
            ask(Some(&have("1.2.0", true)), true, None, None).1,
            Offer::Uninstall
        );
    }

    #[test]
    fn the_end_of_the_guide_gets_what_is_newer_or_failed() {
        let entry = entry();
        let get =
            |mine: Option<&Installed>, taken, failed| is_worth_getting(&entry, mine, taken, failed);
        assert!(get(Some(&have("1.0.0", false)), true, false));
        assert!(get(Some(&have("1.2.0", true)), true, false));
        assert!(!get(Some(&have("1.2.0", false)), true, false));
        assert!(!get(Some(&have("1.3.0", false)), true, false));
        // Stopped or taken away by the owner; a folder of theirs with the name.
        assert!(!get(None, false, false) && !get(None, true, true));
        assert!(get(None, false, true));
    }

    #[test]
    fn a_theme_only_for_the_original_or_for_a_newer_one_has_no_download() {
        let mut only_there = entry();
        only_there["license"]["spdx"] = "LicenseRef-Art".into();
        let mut newer = entry();
        newer["minAppVersion"] = "9.0.0".into();
        for entry in [only_there, newer] {
            for lang in [Lang::English, Lang::Portuguese] {
                let (line, what) = offer(lang, &entry, None, false, None, None);
                assert!(what == Offer::Nothing && !line.is_empty() && !line.contains('{'));
            }
        }
    }
}
