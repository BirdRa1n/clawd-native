use crate::clips::clip_for;
use crate::hooks::Places;
use crate::menu::{self, Action};
use crate::pet::Pet;
use crate::report;
use agents::claude::{self, Hook, HookStatus};
use clawd_core::{Machine, Rules, Shown};
use dispatch2::MainThreadBound;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use platform::find_owner;
use platform::macos::{
    CursorMonitor, ExitMonitor, StatusItem, Timer, on_main, read_process, show_alert,
};
use server::{Report, Server};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Connects the agents' events to the pet. Everything here runs on the main thread.
pub struct App {
    mtm: MainThreadMarker,
    this: Weak<Self>,
    places: Places,
    pet: Rc<Pet>,
    machine: RefCell<Machine>,
    started: Instant,
    timer: Timer,
    /// When the timer fires, in the machine's time.
    wakes_at: Cell<Option<u64>>,
    /// The processes of the sessions, as of the machine's version.
    watched: RefCell<BTreeMap<u32, ExitMonitor>>,
    watched_version: Cell<u64>,
    /// Only while awake.
    cursor: RefCell<Option<CursorMonitor>>,
    /// `None` until the first check, then what it found.
    hook: RefCell<Option<Option<Hook>>>,
    /// What the open menu does.
    actions: RefCell<Vec<Action>>,
    status_item: OnceCell<StatusItem>,
    server: RefCell<Option<Server>>,
}

/// The app, reachable from other threads.
type Remote = Arc<MainThreadBound<Weak<App>>>;

impl App {
    pub fn start(mtm: MainThreadMarker) -> io::Result<Rc<Self>> {
        let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home folder"))?;
        let places = Places::new(home.clone());
        let pet = Pet::new(mtm, home.join(".clawd-native/pet.json"), "idle")?;
        let app = Rc::new_cyclic(|this: &Weak<Self>| {
            let weak = this.clone();
            let on_fire = move || {
                if let Some(app) = weak.upgrade() {
                    app.wakes_at.set(None);
                    app.update(Machine::tick);
                }
            };
            Self {
                mtm,
                this: this.clone(),
                places: places.clone(),
                pet,
                machine: RefCell::new(Machine::new(Rules::default(), 0)),
                started: Instant::now(),
                timer: Timer::new(mtm, on_fire),
                wakes_at: Cell::default(),
                watched: RefCell::default(),
                watched_version: Cell::default(),
                cursor: RefCell::default(),
                hook: RefCell::default(),
                actions: RefCell::default(),
                status_item: OnceCell::new(),
                server: RefCell::default(),
            }
        });

        let (titles, choose) = (app.titles(), app.choose());
        app.pet.set_menu(titles, choose);
        let icon = include_bytes!("../../../assets/test-pet/menu-bar.svg");
        let status_item = StatusItem::new(mtm, icon, "Clawd Native", app.titles(), app.choose())
            .ok_or_else(|| io::Error::other("unreadable menu bar icon"))?;
        app.status_item.get_or_init(|| status_item);

        let remote = app.remote();
        let server = Server::start(&home, move |report| receive(report, remote.clone()))?;
        app.server.replace(Some(server));
        app.set_asleep(false);
        app.update(Machine::tick);

        let remote = app.remote();
        std::thread::spawn(move || {
            let hook = places.check();
            with_app(remote, move |app| {
                app.hook.replace(Some(hook));
            });
        });
        Ok(app)
    }

    /// Do Not Disturb.
    pub fn set_asleep(&self, asleep: bool) {
        let weak = self.this.clone();
        let monitor = (!asleep).then(|| {
            CursorMonitor::new(self.mtm, move |cursor| {
                if let Some(app) = weak.upgrade() {
                    app.pet.look(cursor);
                    app.update(Machine::on_cursor);
                }
            })
        });
        self.cursor.replace(monitor);
        self.update(|machine, now| machine.set_do_not_disturb(asleep, now));
    }

    /// The only way to change the machine: shows the result and plans the next wake-up.
    fn update(&self, change: impl FnOnce(&mut Machine, u64) -> Option<Shown>) {
        let now = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let (shown, wake, version) = {
            let mut machine = self.machine.borrow_mut();
            let shown = change(&mut machine, now);
            (shown, machine.next_wake(), machine.version())
        };
        if let Some(shown) = shown {
            report(self.pet.show(clip_for(shown)));
        }
        // A wake-up that moved later, as with every cursor move, is planned again when it fires.
        if let Some(wake) = wake
            && self.wakes_at.get().is_none_or(|planned| wake < planned)
        {
            self.wakes_at.set(Some(wake));
            let after = Duration::from_millis(wake.saturating_sub(now));
            self.timer.set(Some(after));
        }
        if self.watched_version.replace(version) != version {
            self.watch_processes();
        }
    }

    fn watch_processes(&self) {
        let pids = self.machine.borrow().pids();
        let mut watched = self.watched.borrow_mut();
        watched.retain(|pid, _| pids.contains(pid));
        for pid in pids {
            watched.entry(pid).or_insert_with(|| {
                let weak = self.this.clone();
                ExitMonitor::new(self.mtm, pid, move || {
                    if let Some(app) = weak.upgrade() {
                        app.update(|machine, now| machine.on_process_gone(pid, now));
                    }
                })
            });
        }
    }

    fn hook_status(&self) -> Option<HookStatus> {
        let hook = self.hook.borrow();
        Some(self.places.status(hook.as_ref()?.as_ref()))
    }

    /// The same menu opens from the pet and from the menu bar.
    fn titles(&self) -> impl Fn() -> Vec<String> + 'static {
        let weak = self.this.clone();
        move || {
            let Some(app) = weak.upgrade() else {
                return Vec::new();
            };
            let asleep = app.cursor.borrow().is_none();
            let items = menu::items(asleep, app.hook_status().as_ref());
            let (titles, actions) = items
                .into_iter()
                .map(|(title, action)| (title.to_owned(), action))
                .unzip();
            app.actions.replace(actions);
            titles
        }
    }

    fn choose(&self) -> impl Fn(usize) + 'static {
        let weak = self.this.clone();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let action = app.actions.borrow().get(index).copied();
            match action {
                Some(Action::Sleep) => app.set_asleep(true),
                Some(Action::Wake) => app.set_asleep(false),
                Some(Action::InstallHooks) => app.install_hooks(),
                Some(Action::RemoveHooks) => app.remove_hooks(),
                Some(Action::ExplainHooks) => app.explain_hooks(),
                Some(Action::Quit) => app.quit(),
                None => {}
            }
        }
    }

    fn install_hooks(&self) {
        let (places, remote) = (self.places.clone(), self.remote());
        std::thread::spawn(move || {
            let result = places.install();
            with_app(remote, move |app| match result {
                Ok(hook) => {
                    app.hook.replace(Some(Some(hook)));
                    let text = "Claude Code sessions that start from now on move the pet.";
                    show_alert(app.mtm, "Hooks installed", text);
                }
                Err(error) => app.hooks_failed("installed", &error),
            });
        });
    }

    fn remove_hooks(&self) {
        match claude::uninstall(&self.places.claude) {
            Ok(()) => show_alert(
                self.mtm,
                "Hooks removed",
                "Claude Code no longer talks to the pet.",
            ),
            Err(error) => self.hooks_failed("removed", &error),
        }
    }

    fn explain_hooks(&self) {
        if let Some(HookStatus::Unreadable(reason)) = self.hook_status() {
            let text = format!("{reason}\n\nThe file was not changed.");
            show_alert(
                self.mtm,
                "Claude Code's settings.json cannot be read",
                &text,
            );
        }
    }

    fn hooks_failed(&self, what: &str, error: &io::Error) {
        let title = format!("The hooks were not {what}");
        show_alert(self.mtm, &title, &error.to_string());
    }

    fn quit(&self) {
        // `terminate` ends the process without running `Drop`.
        self.server.replace(None);
        NSApplication::sharedApplication(self.mtm).terminate(None);
    }

    fn remote(&self) -> Remote {
        Arc::new(MainThreadBound::new(self.this.clone(), self.mtm))
    }
}

fn with_app(remote: Remote, work: impl FnOnce(&App) + Send + 'static) {
    on_main(move |mtm| {
        if let Some(app) = remote.get(mtm).upgrade() {
            work(&app);
        }
    });
}

/// Runs on the server's threads, while the hook still waits and its processes can be read.
fn receive(
    Report {
        mut event,
        hook_pid,
    }: Report,
    remote: Remote,
) {
    if let Some(pid) = hook_pid {
        let owner = find_owner(pid, read_process);
        event.agent_pid = owner.agent;
        event.source_pid = owner.source;
        event.headless |= owner.headless;
    }
    with_app(remote, move |app| {
        app.update(|machine, now| machine.on_event(event, now));
    });
}
