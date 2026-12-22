//! The tools found on this Mac that are not connected yet, and the programs the owner
//! registered by hand, on the *AI Coding Tools* tab.

use super::settings_window::{Target, say};
use super::{App, Server, show_alert, with_app};
use crate::tools::{self, Tool};
use agents::custom::{self, Application};
use agents::install::Status;
use platform::native::{Input, PageRow, PageSection, choose_program};
use serde_json::Value;
use std::path::Path;
use ui::Lang;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ProgramRow {
    /// Connects these tools.
    Connect(Vec<&'static str>),
    /// Says no more that these are here.
    Later(Vec<&'static str>),
    Add,
    Remove(String),
}

/// The tools that are here and were neither connected nor put off.
fn found(tools: &[Tool], dismissed: &Value) -> Vec<(&'static str, &'static str)> {
    let put_off = |id: &str| {
        dismissed
            .as_array()
            .is_some_and(|ids| ids.iter().any(|it| it == id))
    };
    (tools.iter())
        .filter(|tool| tool.status == Status::Missing && !put_off(tool.id))
        .map(|tool| (tool.id, tool.name))
        .collect()
}

fn sections(
    lang: Lang,
    found: &[(&'static str, &'static str)],
    programs: &[Application],
    targets: &mut Vec<Target>,
) -> Vec<PageSection> {
    let mut row = |what, label: String, description: String, button: &str| {
        targets.push(Target::Program(what));
        PageRow {
            id: targets.len() - 1,
            label,
            description,
            input: Input::Button(say(lang, button)),
            enabled: true,
        }
    };
    let mut out = Vec::new();
    if !found.is_empty() {
        let ids: Vec<_> = found.iter().map(|(id, _)| *id).collect();
        let names: Vec<_> = found.iter().map(|(_, name)| *name).collect();
        let about = say(lang, "ownFoundToolsDesc");
        let later = say(lang, "ownFoundLater");
        out.push(PageSection {
            title: say(lang, "ownFoundTools"),
            rows: vec![
                row(
                    ProgramRow::Connect(ids.clone()),
                    names.join(", "),
                    about,
                    "agentInstallAllDetected",
                ),
                row(
                    ProgramRow::Later(ids),
                    later,
                    say(lang, "ownFoundLaterDesc"),
                    "ownFoundLater",
                ),
            ],
        });
    }
    let mut rows: Vec<PageRow> = (programs.iter())
        .map(|program| {
            let about = format!(
                "{}\n{}\n{}",
                program.id,
                program.executable_path,
                say(lang, "ownProgramDesc")
            );
            let remove = ProgramRow::Remove(program.id.clone());
            row(remove, program.name.clone(), about, "customToolRemove")
        })
        .collect();
    let add = say(lang, "customToolManualAdd");
    rows.push(row(ProgramRow::Add, add, String::new(), "ownAdd"));
    out.push(PageSection {
        title: say(lang, "customToolDiscoveryTitle"),
        rows,
    });
    out
}

impl App {
    fn programs(&self) -> Vec<Application> {
        custom::from_settings(self.settings.borrow().get("customApplications"))
    }

    pub(super) fn program_sections(
        &self,
        lang: Lang,
        targets: &mut Vec<Target>,
    ) -> Vec<PageSection> {
        let tools = tools::tools(&self.places.home, None);
        let dismissed = self
            .settings
            .borrow()
            .get("dismissedAgentInstallHints")
            .clone();
        sections(lang, &found(&tools, &dismissed), &self.programs(), targets)
    }

    /// The server hears the registered programs, and what is no longer there leaves the pet.
    pub(super) fn programs_changed(&self) {
        let programs = self.programs();
        let ids: Vec<String> = programs.iter().map(|it| it.id.clone()).collect();
        tools::set_custom(&programs);
        if let Some(server) = &*self.server.borrow() {
            Server::set_custom_agents(server, ids.clone());
        }
        let gone: Vec<String> = (self.machine.borrow().snapshot().sessions.into_iter())
            .map(|session| session.agent)
            .filter(|agent| custom::is_id(agent) && !ids.contains(agent))
            .collect();
        for agent in gone {
            self.update(|machine, now| machine.forget_agent(&agent, now));
        }
    }

    pub(super) fn program_row_pressed(&self, row: ProgramRow) {
        match row {
            ProgramRow::Connect(agents) => self.connect_tools(agents),
            ProgramRow::Later(agents) => {
                let key = "dismissedAgentInstallHints";
                let mut ids = self.settings.borrow().get(key).as_array().cloned();
                let more = agents.into_iter().map(Value::from);
                ids.get_or_insert_default().extend(more);
                self.change_setting(key, ids.into());
            }
            ProgramRow::Remove(id) => {
                let left = self.programs().into_iter().filter(|it| it.id != id);
                let left: Vec<Value> = left.map(|it| it.to_value()).collect();
                self.change_setting("customApplications", left.into());
            }
            ProgramRow::Add => {
                let weak = self.this.clone();
                let title = say(self.lang(), "customToolManualAdd");
                choose_program(self.mtm, &title, move |path| {
                    if let Some(app) = weak.upgrade() {
                        app.add_program(&path);
                        app.refresh_settings();
                    }
                });
            }
        }
    }

    fn add_program(&self, path: &Path) {
        let lang = self.lang();
        let title = say(lang, "customToolDiscoveryTitle");
        let Some(program) = custom::identify(&path.to_string_lossy()) else {
            return show_alert(self.mtm, &title, &say(lang, "customToolNotRecognized"));
        };
        let mut programs = self.programs();
        programs.retain(|known| known.id != program.id);
        if programs.len() >= custom::MAX {
            return show_alert(self.mtm, &title, &say(lang, "ownProgramsFull"));
        }
        programs.push(program);
        let programs: Vec<Value> = programs.iter().map(Application::to_value).collect();
        self.change_setting("customApplications", programs.into());
    }

    /// One after the other, with one message at the end.
    fn connect_tools(&self, agents: Vec<&'static str>) {
        let (home, remote) = (self.places.home.clone(), self.remote());
        std::thread::spawn(move || {
            let lines: Vec<String> = (agents.into_iter())
                .map(|agent| {
                    let name = crate::remote::agent_name(agent);
                    match tools::connect(&home, agent) {
                        Ok(None) => format!("✓ {name}"),
                        Ok(Some(warning)) => format!("✓ {name}: {warning}"),
                        Err(error) => format!("⚠ {name}: {error}"),
                    }
                })
                .collect();
            with_app(remote, move |app| {
                app.doctor.forget();
                app.refresh_settings();
                let title = say(app.lang(), "agentInstallAllDetected");
                show_alert(app.mtm, &title, &lines.join("\n"));
            });
        });
    }

    /// Whether Codex's temporary chats at work move the pet.
    pub(super) fn apply_temporary_chats(&self) {
        let quiet = self.settings.borrow().hidden_chats().active;
        self.update(|machine, now| machine.set_quiet_temporary(quiet, now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_new_tools_are_told_of_and_programs_have_their_buttons() {
        let tool = |id, status| Tool {
            id,
            name: id,
            status,
        };
        let tools = [
            tool("codex", Status::Missing),
            tool("cursor-agent", Status::Installed),
            tool("goose", Status::Missing),
        ];
        assert_eq!(found(&tools, &json!(["goose"])), [("codex", "codex")]);
        assert_eq!(found(&tools, &json!([])).len(), 2);

        let programs = custom::from_settings(&json!([{
            "id": "custom-my-tool-0123456789ab", "name": "My Tool",
            "sourcePath": "/x/my-tool", "executablePath": "/x/my-tool", "processName": "my-tool",
        }]));
        let mut targets = vec![Target::Nothing];
        let none = sections(Lang::English, &[], &[], &mut targets);
        assert_eq!((none.len(), none[0].rows.len()), (1, 1));
        let mut targets = vec![Target::Nothing];
        let all = sections(
            Lang::English,
            &[("codex", "Codex")],
            &programs,
            &mut targets,
        );
        let rows: Vec<_> = all.iter().flat_map(|section| &section.rows).collect();
        assert!(rows.iter().enumerate().all(|(at, row)| row.id == at + 1));
        assert_eq!(rows[2].label, "My Tool");
        let remove = ProgramRow::Remove("custom-my-tool-0123456789ab".into());
        assert!(matches!(&targets[3], Target::Program(row) if *row == remove));
        assert!(matches!(&targets[4], Target::Program(ProgramRow::Add)));
    }
}
