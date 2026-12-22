//! The Doctor tab: what each check found, and a button for what the app can set right.

use super::settings_window::{Target, say};
use super::{App, Server, show_alert, with_app};
use crate::tools;
use doctor::{Fix, Level, Report};
use platform::macos::{Input, Page, PageRow, PageSection};
use std::cell::{Cell, RefCell};
use ui::Lang;

#[derive(Default)]
pub(super) struct Doctor {
    report: RefCell<Option<Report>>,
    checking: Cell<bool>,
}

impl Doctor {
    pub fn forget(&self) {
        self.report.take();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DoctorRow {
    Again,
    Show,
    Repair(String),
    TurnOnBubbles,
}

fn title(id: &str) -> &'static str {
    match id {
        "prefs-readability" => "ownDoctorPrefs",
        "local-server" => "ownDoctorServer",
        "agent-integrations" => "ownDoctorAgents",
        "permission-bubble-policy" => "ownDoctorBubbles",
        "theme-health" => "ownDoctorTheme",
        "remote-ssh" => "ownHosts",
        _ => "ownDoctor",
    }
}

fn sections(lang: Lang, report: Option<&Report>) -> (Vec<PageSection>, Vec<Target>) {
    let mut targets = Vec::new();
    let mut row = |target, label: String, description: String, input| {
        targets.push(target);
        PageRow {
            id: targets.len() - 1,
            label,
            description,
            input,
            enabled: true,
        }
    };
    let words = match report.map(|report| report.overall().level) {
        None => "ownDoctorChecking",
        Some(Level::Pass | Level::Info) => "ownDoctorWell",
        Some(_) => "ownDoctorIssues",
    };
    let button = |key| Input::Button(say(lang, key));
    let result = Input::Note(say(lang, words));
    let mut top = vec![row(
        Target::Nothing,
        say(lang, "ownDoctorResult"),
        String::new(),
        result,
    )];
    let Some(report) = report else {
        let sections = vec![PageSection {
            title: String::new(),
            rows: top,
        }];
        return (sections, targets);
    };
    for (what, label, press) in [
        (DoctorRow::Again, "ownDoctorAgain", "ownDoctorAgain"),
        (DoctorRow::Show, "ownDoctorReport", "ownDoctorShow"),
    ] {
        let label = say(lang, label);
        top.push(row(
            Target::Doctor(what),
            label,
            String::new(),
            button(press),
        ));
    }
    let mut out = vec![PageSection {
        title: String::new(),
        rows: top,
    }];
    for check in &report.checks {
        let mark = match check.level {
            Level::Pass => "✓",
            Level::Info => "ⓘ",
            Level::Warning | Level::Critical => "⚠",
        };
        let mut text = check.detail.clone();
        if let Some(hint) = &check.hint {
            text = format!("{text}\n→ {hint}");
        }
        let mut rows = vec![row(
            Target::Nothing,
            format!("{mark} {}", say(lang, title(check.id))),
            text,
            Input::Note(String::new()),
        )];
        for fix in &check.fixes {
            let (what, label, press) = match fix {
                Fix::Repair(agent) => (
                    DoctorRow::Repair(agent.clone()),
                    crate::remote::agent_name(agent).to_owned(),
                    "ownDoctorRepair",
                ),
                Fix::TurnOnPermissionBubbles => (
                    DoctorRow::TurnOnBubbles,
                    say(lang, "ownDoctorBubbles"),
                    "ownDoctorTurnOn",
                ),
                // Its hint says so.
                Fix::RestartApp => continue,
            };
            rows.push(row(
                Target::Doctor(what),
                label,
                String::new(),
                button(press),
            ));
        }
        out.push(PageSection {
            title: String::new(),
            rows,
        });
    }
    (out, targets)
}

impl App {
    pub(super) fn doctor_page(&self, lang: Lang) -> Page {
        if self.doctor.report.borrow().is_none() {
            self.check_health();
        }
        let (sections, targets) = sections(lang, self.doctor.report.borrow().as_ref());
        self.settings_rows.replace(targets);
        Page {
            title: say(lang, "ownDoctor"),
            subtitle: say(lang, "ownDoctorDesc"),
            sections,
        }
    }

    /// On another thread: it reads every tool's files.
    fn check_health(&self) {
        if self.doctor.checking.replace(true) {
            return;
        }
        let home = self.places.home.clone();
        let keys = [
            "agents",
            "permissionBubblesEnabled",
            "hideBubbles",
            "customApplications",
        ];
        let settings = self.settings.borrow().values(&keys);
        let port = self.server.borrow().as_ref().map(Server::port);
        let (asleep, remote) = (self.asleep.get(), self.remote());
        let (theme, computers) = (self.theme_problem(), self.host_states());
        std::thread::spawn(move || {
            let report = tools::doctor_report(&home, &settings, port, asleep, theme, computers);
            with_app(remote, move |app| {
                app.doctor.checking.set(false);
                app.doctor.report.replace(Some(report));
                app.refresh_settings();
            });
        });
    }

    /// The theme on screen is another one: the chosen one could not be opened.
    fn theme_problem(&self) -> Option<String> {
        let settings = self.settings.borrow();
        let chosen = settings.theme()?;
        let shown = self.pet.theme();
        (chosen != shown).then(|| format!("{chosen} is chosen, but {shown} is shown"))
    }

    pub(super) fn doctor_row_pressed(&self, row: DoctorRow) {
        match row {
            DoctorRow::Show => {
                let text = self.doctor.report.borrow().as_ref().map(Report::text);
                return show_alert(self.mtm, "Doctor", &text.unwrap_or_default());
            }
            DoctorRow::Again => {}
            DoctorRow::Repair(agent) => self.connect_tool(agent),
            DoctorRow::TurnOnBubbles => {
                self.change_setting("hideBubbles", false.into());
                self.change_setting("permissionBubblesEnabled", true.into());
            }
        }
        self.doctor.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use doctor::Check;

    #[test]
    fn a_problem_the_app_can_fix_has_its_button() {
        let (waiting, _) = sections(Lang::English, None);
        assert_eq!(waiting[0].rows.len(), 1);
        let check = Check {
            id: "agent-integrations",
            level: Level::Warning,
            detail: "warning: codex is partly connected".into(),
            hint: Some("Repair it.".into()),
            fixes: vec![Fix::Repair("codex".into()), Fix::RestartApp],
        };
        let report = Report {
            checks: vec![check],
        };
        let (sections, targets) = sections(Lang::English, Some(&report));
        let rows: Vec<_> = sections.iter().flat_map(|section| &section.rows).collect();
        assert!(rows.iter().enumerate().all(|(at, row)| row.id == at));
        assert_eq!(rows[0].input, Input::Note("Needs attention".into()));
        assert_eq!(rows[3].label, "⚠ AI tools");
        assert!(rows[3].description.ends_with("→ Repair it."));
        assert_eq!(rows[4].label, "Codex CLI");
        let repair = DoctorRow::Repair("codex".into());
        assert!(matches!(&targets[4], Target::Doctor(row) if *row == repair));
        assert_eq!(rows.len(), 5);
    }
}
