//! The computers followed through SSH: their page in the Settings window, and for each one
//! that is followed a tunnel and the way in at this end of it.

use super::settings_window::{Target, say};
use super::{App, show_alert, with_app};
use ::channels::secrets::{Keychain, Secrets};
use ::remote::deploy::{self, Done, Problem, Remote};
use ::remote::profile::{PORTS, Profile, list};
use ::remote::ssh::{self, Reason};
use ::remote::tunnel::{Setup, State, Tunnel};
use platform::macos::{Change, Input, Page, PageRow, PageSection};
use serde_json::{Value, json};
use server::{Ingress, Origin};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use ui::Lang;

const SSH: &str = "/usr/bin/ssh";

/// Dropped in this order: the tunnel ends before its way in.
struct Followed {
    tunnel: Tunnel,
    _ingress: Ingress,
    /// Tells its states from those of an earlier tunnel to the same computer.
    number: u64,
    state: State,
}

#[derive(Default)]
pub(super) struct Hosts {
    followed: RefCell<HashMap<String, Followed>>,
    /// Those whose files are being changed now.
    busy: RefCell<Vec<String>>,
    next: Cell<u64>,
}

impl Hosts {
    /// The Mac woke up: no need to sit out the wait.
    pub fn try_now(&self) {
        for host in self.followed.borrow().values() {
            if !matches!(host.state, State::Connected | State::Connecting) {
                host.tunnel.try_now();
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HostRow {
    Add,
    Follow(String),
    Install(String),
    Uninstall(String),
    Remove(String),
}

fn account(id: &str) -> String {
    format!("ssh-{id}")
}

fn why(reason: Reason) -> &'static str {
    match reason {
        Reason::Refused => "ownHostRefused",
        Reason::HostKey => "ownHostKey",
        Reason::PortTaken => "ownHostPort",
        Reason::Configuration => "ownHostConfig",
        Reason::KeyFile => "ownHostKeyFile",
        Reason::UnknownHost => "ownHostUnknown",
        Reason::Network => "ownHostNetwork",
        Reason::Other => "ownHostOther",
    }
}

fn state_words(lang: Lang, state: State) -> String {
    match state {
        State::Connecting => say(lang, "ownStatusConnecting"),
        State::Connected => say(lang, "ownHostConnected"),
        State::Failed(reason) => say(lang, why(reason)),
        State::Waiting(reason, _) => {
            format!("{} ({})", say(lang, why(reason)), say(lang, "ownHostRetry"))
        }
    }
}

/// `name`, `user@name` or either with `:port`, as a profile with an id that `taken` lacks.
fn typed(text: &str, taken: &[Profile]) -> Option<Profile> {
    let text = text.trim();
    let (host, port) = match text.rsplit_once(':') {
        Some((host, port)) => (host, Some(port.parse::<u16>().ok()?)),
        None => (text, None),
    };
    let id = (1..)
        .map(|number| format!("host-{number}"))
        .find(|id| taken.iter().all(|other| other.id != *id))?;
    let label: String = text.chars().take(100).collect();
    // The last one: a pet that runs there too takes the first.
    let value = json!({ "id": id, "label": label, "host": host, "port": port,
        "remoteForwardPort": PORTS.end() });
    Profile::parse(&value).ok()
}

/// A page's rows and what each stands for. `state` is the line about a computer.
fn sections(
    lang: Lang,
    hosts: &[Profile],
    state: &dyn Fn(&Profile) -> String,
    is_busy: &dyn Fn(&str) -> bool,
) -> (Vec<PageSection>, Vec<Target>) {
    let mut targets = Vec::new();
    let mut row = |target, label: &str, why: &str, input, enabled| {
        targets.push(target);
        PageRow {
            id: targets.len() - 1,
            label: say(lang, label),
            description: if why.is_empty() {
                String::new()
            } else {
                say(lang, why)
            },
            input,
            enabled,
        }
    };
    let mut out = vec![PageSection {
        title: String::new(),
        rows: vec![row(
            Target::Host(HostRow::Add),
            "ownHostAdd",
            "ownHostAddDesc",
            Input::Text {
                value: String::new(),
                placeholder: say(lang, "ownHostExample"),
            },
            true,
        )],
    }];
    for host in hosts {
        let free = !is_busy(&host.id);
        let button = |key| Input::Button(say(lang, key));
        let id = || host.id.clone();
        out.push(PageSection {
            title: host.label.clone(),
            rows: vec![
                row(
                    Target::Nothing,
                    "ownHostState",
                    "",
                    Input::Note(state(host)),
                    true,
                ),
                row(
                    Target::Host(HostRow::Install(id())),
                    "ownHostInstall",
                    "ownHostInstallDesc",
                    button("ownHostInstallGo"),
                    free,
                ),
                row(
                    Target::Host(HostRow::Follow(id())),
                    "ownHostFollow",
                    "ownHostFollowDesc",
                    Input::Switch(host.connect_at_start),
                    free,
                ),
                row(
                    Target::Host(HostRow::Uninstall(id())),
                    "ownHostUninstall",
                    "ownHostUninstallDesc",
                    button("ownRemove"),
                    free,
                ),
                row(
                    Target::Host(HostRow::Remove(id())),
                    "ownHostRemove",
                    "ownHostRemoveDesc",
                    button("ownRemove"),
                    free,
                ),
            ],
        });
    }
    (out, targets)
}

/// What to tell after the files there were changed, or not.
fn outcome(lang: Lang, installing: bool, result: &Result<Done, Problem>) -> (String, String) {
    let failed = |text: String| (say(lang, "ownStatusProblem"), text);
    let done = match result {
        Ok(done) => done,
        Err(Problem::Ssh(reason)) => return failed(say(lang, why(*reason))),
        Err(Problem::NoNode) => return failed(say(lang, "ownHostNoNode")),
        Err(Problem::Changed(path)) => {
            return failed(format!("{} {path}", say(lang, "ownHostChanged")));
        }
        Err(Problem::Other(text)) => return failed(text.clone()),
    };
    let mut lines = Vec::new();
    if !done.agents.is_empty() {
        let names = done.agents.iter().map(|id| crate::remote::agent_name(id));
        lines.push(names.collect::<Vec<_>>().join(", "));
    }
    for (agent, error) in &done.skipped {
        let name = crate::remote::agent_name(agent);
        lines.push(format!("{}: {name} ({error})", say(lang, "ownHostSkipped")));
    }
    if lines.is_empty() && installing {
        lines.push(say(lang, "ownHostNothing"));
    }
    let title = match (installing, done.agents.is_empty()) {
        (true, true) => "ownStatusProblem",
        (true, false) => "ownHostInstalled",
        (false, _) => "ownHostRemoved",
    };
    (say(lang, title), lines.join("\n"))
}

impl App {
    fn host_list(&self) -> Vec<Profile> {
        list(self.settings.borrow().get("remoteSsh"))
    }

    fn save_hosts(&self, hosts: &[Profile]) {
        let hosts: Vec<Value> = hosts.iter().map(Profile::to_value).collect();
        self.change_setting("remoteSsh", json!({ "profiles": hosts }));
    }

    pub(super) fn hosts_page(&self, lang: Lang) -> Page {
        let is_busy = |id: &str| self.hosts.busy.borrow().iter().any(|busy| busy == id);
        let state = |host: &Profile| {
            if is_busy(&host.id) {
                return say(lang, "ownHostWorking");
            }
            match self.hosts.followed.borrow().get(&host.id) {
                Some(followed) => state_words(lang, followed.state),
                None if host.connect_at_start => say(lang, "ownHostNoHooks"),
                None => say(lang, "ownStatusOff"),
            }
        };
        let (sections, targets) = sections(lang, &self.host_list(), &state, &is_busy);
        self.settings_rows.replace(targets);
        Page {
            title: say(lang, "ownHosts"),
            subtitle: say(lang, "ownHostsDesc"),
            sections,
        }
    }

    pub(super) fn host_row_changed(&self, row: HostRow, change: Change) {
        match (row, change) {
            (HostRow::Add, Change::Text(text)) if !text.trim().is_empty() => {
                let mut hosts = self.host_list();
                match typed(&text, &hosts) {
                    Some(host) => {
                        hosts.push(host);
                        self.save_hosts(&hosts);
                    }
                    None => {
                        let lang = self.lang();
                        let (title, why) = ("ownHostWrong", "ownHostWrongDesc");
                        show_alert(self.mtm, &say(lang, title), &say(lang, why));
                    }
                }
            }
            (HostRow::Follow(id), Change::Flag(on)) => {
                self.set_followed(&id, on);
            }
            (HostRow::Install(id), Change::Press) => self.change_host(&id, true),
            (HostRow::Uninstall(id), Change::Press) => self.change_host(&id, false),
            (HostRow::Remove(id), Change::Press) => {
                self.ask_first(
                    "ownHostRemove",
                    "ownHostRemoveDesc",
                    "ownRemove",
                    move |app| {
                        app.hosts.followed.borrow_mut().remove(&id);
                        app.forget_host_sessions(&id);
                        let mut hosts = app.host_list();
                        hosts.retain(|host| host.id != id);
                        app.save_hosts(&hosts);
                        // Another computer may get this id.
                        let _ = Keychain.delete(&account(&id));
                    },
                );
            }
            _ => {}
        }
    }

    /// Saves whether a computer is followed, and starts or stops it.
    fn set_followed(&self, id: &str, on: bool) {
        let mut hosts = self.host_list();
        let Some(host) = hosts.iter_mut().find(|host| host.id == id) else {
            return;
        };
        host.connect_at_start = on;
        let host = host.clone();
        self.save_hosts(&hosts);
        self.hosts.followed.borrow_mut().remove(id);
        if on {
            self.follow(host);
        } else {
            self.forget_host_sessions(id);
        }
    }

    /// Those that the owner left on.
    pub(super) fn follow_hosts(&self) {
        for host in self.host_list() {
            if host.connect_at_start {
                self.follow(host);
            }
        }
    }

    fn follow(&self, host: Profile) {
        // Without the hooks there is nothing to hear.
        let Some(secret) = Keychain.get(&account(&host.id)) else {
            return;
        };
        let origin = Origin {
            profile: host.id.clone(),
            label: host.label.clone(),
            secret,
        };
        let ingress = match self.server.borrow().as_ref() {
            Some(server) => server.open_ingress(origin),
            None => return,
        };
        let number = self.hosts.next.get();
        self.hosts.next.set(number + 1);
        let id = host.id.clone();
        let (remote, of) = (self.remote(), id.clone());
        let started = ingress.and_then(|ingress| {
            let setup = Setup {
                program: SSH.into(),
                profile: host,
                local_port: ingress.port(),
                wait: ssh::wait,
            };
            let tunnel = Tunnel::start(setup, move |state| {
                let id = of.clone();
                with_app(remote.clone(), move |app| {
                    app.host_state(&id, number, state);
                });
            })?;
            Ok(Followed {
                tunnel,
                _ingress: ingress,
                number,
                state: State::Connecting,
            })
        });
        match started {
            Ok(followed) => {
                self.hosts.followed.borrow_mut().insert(id, followed);
            }
            Err(error) => eprintln!("ssh: {error}"),
        }
    }

    /// The computer a session runs on, when it is not this one.
    pub(super) fn host_of(&self, session: &str) -> Option<String> {
        let id = session.strip_prefix("ssh:")?.split(':').next()?;
        let host = self.host_list().into_iter().find(|host| host.id == id);
        Some(host.map_or_else(|| id.to_owned(), |host| host.label))
    }

    /// Nobody knows any more what happens there.
    fn forget_host_sessions(&self, id: &str) {
        let start = format!("ssh:{id}:");
        let sessions = self.machine.borrow().snapshot().sessions;
        for session in sessions.iter().filter(|it| it.id.starts_with(&start)) {
            self.update(|machine, now| machine.forget_session(&session.id, now));
        }
    }

    /// Each followed computer, what its connection says and whether that is a problem.
    pub(super) fn host_states(&self) -> Vec<(String, String, bool)> {
        let followed = self.hosts.followed.borrow();
        (self.host_list().into_iter())
            .filter(|host| host.connect_at_start)
            .map(|host| match followed.get(&host.id) {
                Some(it) => {
                    let bad = matches!(it.state, State::Failed(_) | State::Waiting(..));
                    (host.label, state_words(self.lang(), it.state), bad)
                }
                None => (host.label, say(self.lang(), "ownHostNoHooks"), true),
            })
            .collect()
    }

    fn host_state(&self, id: &str, number: u64, state: State) {
        let before = match self.hosts.followed.borrow_mut().get_mut(id) {
            Some(host) if host.number == number => std::mem::replace(&mut host.state, state),
            _ => return,
        };
        // A connection that comes back at once keeps them.
        let lost = matches!(state, State::Failed(_))
            || (matches!(state, State::Waiting(..)) && before == State::Connecting);
        if lost {
            self.forget_host_sessions(id);
        }
        self.refresh_settings();
    }

    /// Installs or removes the hooks there, on another thread.
    fn change_host(&self, id: &str, installing: bool) {
        let Some(host) = self.host_list().into_iter().find(|host| host.id == id) else {
            return;
        };
        let secret = Keychain.get(&account(id));
        let secret = match secret {
            _ if !installing => String::new(),
            Some(secret) => secret,
            None => {
                let made = deploy::new_secret()
                    .ok()
                    .filter(|secret| Keychain.set(&account(id), secret).is_ok());
                let Some(secret) = made else {
                    let title = say(self.lang(), "ownNotSaved");
                    return show_alert(self.mtm, &title, "Keychain");
                };
                secret
            }
        };
        if !installing {
            // Its hooks would talk to nobody.
            self.set_followed(id, false);
        }
        self.hosts.busy.borrow_mut().push(id.into());
        let remote = self.remote();
        std::thread::spawn(move || {
            let there = Remote {
                program: Path::new(SSH),
                profile: &host,
            };
            let result = if installing {
                there.install(&secret)
            } else {
                there.uninstall()
            };
            with_app(remote, move |app| {
                app.hosts.busy.borrow_mut().retain(|busy| *busy != host.id);
                if installing && result.as_ref().is_ok_and(|done| !done.agents.is_empty()) {
                    app.set_followed(&host.id, true);
                }
                app.refresh_settings();
                let (title, text) = outcome(app.lang(), installing, &result);
                show_alert(app.mtm, &format!("{}: {title}", host.label), &text);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_address_becomes_a_profile() {
        let first = typed(" me@box:2222 ", &[]).unwrap();
        assert_eq!((first.host.as_str(), first.port), ("me@box", Some(2222)));
        assert_eq!((first.id.as_str(), first.remote_port), ("host-1", 23437));
        assert!(!first.connect_at_start);
        assert_eq!(typed("box", &[first]).unwrap().id, "host-2");
        for wrong in [
            "",
            "-oX",
            "a b",
            "box:",
            "box:0",
            "box:99999",
            "a@b@c",
            "ssh box",
        ] {
            assert!(typed(wrong, &[]).is_none(), "{wrong}");
        }
    }

    #[test]
    fn each_row_stands_for_its_computer() {
        let hosts = [typed("one", &[]).unwrap()];
        let state = |_: &Profile| String::from("Off");
        let (sections, targets) = sections(Lang::English, &hosts, &state, &|_| true);
        let rows: Vec<_> = sections.iter().flat_map(|section| &section.rows).collect();
        assert_eq!(rows.len(), targets.len());
        assert!(rows.iter().enumerate().all(|(at, row)| row.id == at));
        assert_eq!(sections[1].title, "one");
        // While its files are being changed, only its state can be read.
        assert!(sections[1].rows[1..].iter().all(|row| !row.enabled));
        assert!(matches!(&targets[5], Target::Host(HostRow::Remove(id)) if id == "host-1"));
    }

    #[test]
    fn the_outcome_says_what_was_left_alone() {
        let done = Done {
            agents: vec!["claude-code"],
            skipped: vec![("codex", "not JSON".into())],
        };
        let (title, text) = outcome(Lang::English, true, &Ok(done));
        assert_eq!(title, "Hooks installed");
        assert!(text.contains("Claude Code\nLeft alone: Codex"), "{text}");
        let (title, _) = outcome(Lang::English, true, &Ok(Done::default()));
        assert_eq!(title, "Problem");
    }
}
