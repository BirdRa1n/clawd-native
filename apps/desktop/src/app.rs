use crate::hooks::Places;
use crate::menu::{Action, Menu};
use crate::pet::{Pet, Touch, random};
use crate::report;
use crate::settings::Settings;
use crate::sounds::{Cue, Sounds};
use crate::themes::{Skin, Themes};
use agents::claude::{self, Hook, HookStatus};
use clawd_core::{Machine, Reactions, Shown, Spin, State};
use dispatch2::MainThreadBound;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use platform::macos::{
    CursorMonitor, ExitMonitor, StatusItem, Timer, low_power_mode, on_main, read_process,
    show_alert,
};
use platform::{MenuItem, find_owner};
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
    themes: Themes,
    settings: RefCell<Settings>,
    /// The theme that was chosen last, which may still be converted.
    wanted: RefCell<String>,
    machine: RefCell<Machine>,
    reactions: RefCell<Reactions>,
    spin: RefCell<Spin>,
    sounds: Sounds,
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
        let own = home.join(".clawd-native");
        let themes = Themes::new(&own);
        let settings = Settings::load(own.join("settings.json"));
        let chosen = settings.theme().map(str::to_owned);
        let ready = chosen.as_deref().and_then(|id| themes.ready(id));
        // Waits for the conversion with the built-in theme.
        let later = chosen.filter(|_| ready.is_none());
        let skin = ready.unwrap_or_else(Skin::fallback);
        let rules = skin.theme.rules();
        let reactions = Reactions::new(skin.theme.reaction_rules(), 0, random);
        let pet = Pet::new(mtm, own.join("pet.json"), skin, State::Idle.into())?;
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
                wanted: RefCell::new(pet.theme()),
                pet,
                themes,
                settings: RefCell::new(settings),
                machine: RefCell::new(Machine::new(rules, 0)),
                reactions: RefCell::new(reactions),
                spin: RefCell::default(),
                sounds: Sounds::new(own.join("sounds")),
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

        app.pet.set_menu(app.items(), app.choose());
        let weak = app.this.clone();
        app.pet.on_touch(move |touch| {
            if let Some(app) = weak.upgrade() {
                app.touched(touch);
            }
        });
        let icon = include_bytes!("../../../assets/menu-bar.svg");
        let status_item = StatusItem::new(mtm, icon, "Clawd Native", app.items(), app.choose())
            .ok_or_else(|| io::Error::other("unreadable menu bar icon"))?;
        app.status_item.get_or_init(|| status_item);

        let remote = app.remote();
        let server = Server::start(&home, move |report| receive(report, remote.clone()))?;
        app.server.replace(Some(server));
        app.set_asleep(false);
        app.update(Machine::tick);

        if let Some(id) = later {
            app.use_theme(id, false);
        }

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
            CursorMonitor::new(self.mtm, move |cursor, pressed| {
                if let Some(app) = weak.upgrade() {
                    if !pressed {
                        app.pet.end_press();
                    }
                    app.cursor_moved(cursor);
                }
            })
        });
        self.cursor.replace(monitor);
        let now = self.now();
        self.reactions.borrow_mut().set_do_not_disturb(asleep, now);
        self.update(|machine, now| machine.set_do_not_disturb(asleep, now));
    }

    fn now(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// The only way to change the machine: shows the result and plans the next wake-up.
    fn update(&self, change: impl FnOnce(&mut Machine, u64) -> Option<Shown>) {
        let now = self.now();
        let shown = change(&mut self.machine.borrow_mut(), now);
        match shown {
            Some(shown) => (self.reactions.borrow_mut()).state_changed(shown.state, now),
            None => self.reactions.borrow_mut().tick(now),
        }
        self.refresh(shown, now);
    }

    fn touched(&self, touch: Touch) {
        let now = self.now();
        {
            let mut reactions = self.reactions.borrow_mut();
            match touch {
                Touch::Click(side) => reactions.click(side, now),
                Touch::Drag(side) => reactions.drag(side, now),
                Touch::DragEnd => reactions.drag_end(now),
                Touch::RightClick => reactions.forget_clicks(),
            }
        }
        self.refresh(None, now);
    }

    fn cursor_moved(&self, cursor: [f64; 2]) {
        let now = self.now();
        self.reactions.borrow_mut().cursor_moved(now);
        self.update(Machine::on_cursor);
        self.pet.look(cursor);
        let mut spin = self.spin.borrow_mut();
        if self.pet.shown().state != State::Idle {
            spin.start_over();
        } else if spin.moved(self.pet.distance(cursor), now) {
            drop(spin);
            self.update(Machine::on_dizzy);
        }
    }

    /// Shows what changed, and plans the next wake-up.
    fn refresh(&self, shown: Option<Shown>, now: u64) {
        let over = self.reactions.borrow().file().map(str::to_owned);
        let appears = shown.filter(|shown| shown.state != self.pet.shown().state);
        if let Some(cue) = appears.and_then(|shown| Cue::of(shown.state)) {
            self.play(cue, now);
        }
        if shown.is_some() || !self.pet.is_over(over.as_deref()) {
            let state = shown.unwrap_or_else(|| self.pet.shown());
            let result = self.pet.show(state, over);
            if result.is_err() {
                // Otherwise it would be tried again with every move of the cursor.
                self.reactions.borrow_mut().state_changed(state.state, now);
            }
            report(result);
        }
        let (wake, version) = {
            let machine = self.machine.borrow();
            let reactions = self.reactions.borrow().next_wake();
            // One more, because `now` has no fractions.
            let rests = self.pet.rest(low_power_mode());
            let rests = rests.map(|left| now + left.as_millis() as u64 + 1);
            let wakes = [machine.next_wake(), reactions, rests];
            (wakes.into_iter().flatten().min(), machine.version())
        };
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

    fn play(&self, cue: Cue, now: u64) {
        let is_asleep = self.cursor.borrow().is_none();
        if !is_asleep && !self.settings.borrow().is_muted() {
            let Skin { theme, folder, .. } = self.pet.skin();
            self.sounds.play(cue, &theme, folder.as_deref(), now);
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
    fn items(&self) -> impl Fn() -> Vec<MenuItem> + 'static {
        let weak = self.this.clone();
        move || {
            let Some(app) = weak.upgrade() else {
                return Vec::new();
            };
            let asleep = app.cursor.borrow().is_none();
            let hooks = app.hook_status();
            let muted = app.settings.borrow().is_muted();
            let themes = app.themes.list();
            let menu = Menu::new(asleep, muted, themes, &app.pet.theme(), hooks.as_ref());
            app.actions.replace(menu.actions);
            menu.items
        }
    }

    fn choose(&self) -> impl Fn(usize) + 'static {
        let weak = self.this.clone();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let action = app.actions.borrow().get(index).cloned();
            match action {
                Some(Action::Sleep) => app.set_asleep(true),
                Some(Action::Wake) => app.set_asleep(false),
                Some(Action::Mute(muted)) => {
                    report(app.settings.borrow_mut().set_muted(muted));
                }
                Some(Action::UseTheme(id)) => app.use_theme(id, true),
                Some(Action::ExplainTheme(id)) => app.explain_theme(&id),
                Some(Action::OpenThemesFolder) => app.open_themes_folder(),
                Some(Action::InstallHooks) => app.install_hooks(),
                Some(Action::RemoveHooks) => app.remove_hooks(),
                Some(Action::ExplainHooks) => app.explain_hooks(),
                Some(Action::Quit) => app.quit(),
                None => {}
            }
        }
    }

    /// Shows a theme as soon as it is converted. `chosen` is whether the user just asked for it:
    /// then it is remembered, and a problem is explained.
    fn use_theme(&self, id: String, chosen: bool) {
        self.wanted.replace(id.clone());
        if let Some(skin) = self.themes.ready(&id) {
            self.theme_prepared(&id, Ok(skin), chosen);
            return;
        }
        let (themes, remote) = (self.themes.clone(), self.remote());
        std::thread::spawn(move || {
            let result = themes.prepare(&id);
            with_app(remote, move |app| app.theme_prepared(&id, result, chosen));
        });
    }

    fn theme_prepared(&self, id: &str, result: Result<Skin, String>, chosen: bool) {
        // Another one was chosen in the meantime.
        if *self.wanted.borrow() != id {
            return;
        }
        let shown = result.and_then(|skin| {
            let rules = (skin.theme.rules(), skin.theme.reaction_rules());
            self.pet.set_skin(skin).map_err(|error| error.to_string())?;
            Ok(rules)
        });
        match shown {
            Ok((rules, reactions)) => {
                let now = self.now();
                self.reactions.borrow_mut().set_rules(reactions, now);
                self.update(|machine, now| {
                    machine.set_rules(rules, now);
                    // The new theme may have a drawing for the kind of work.
                    Some(machine.shown())
                });
                if chosen {
                    report(self.settings.borrow_mut().set_theme(id));
                }
            }
            Err(problem) => {
                self.wanted.replace(self.pet.theme());
                if chosen {
                    show_alert(self.mtm, "The theme was not changed", &problem);
                } else {
                    eprintln!("theme {id}: {problem}");
                }
            }
        }
    }

    fn explain_theme(&self, id: &str) {
        if let Some(problem) = (self.themes.list().into_iter())
            .find(|theme| theme.id == id)
            .and_then(|theme| theme.problem)
        {
            show_alert(self.mtm, "This theme cannot be used", &problem);
        }
    }

    fn open_themes_folder(&self) {
        let folder = &self.themes.folder;
        let open = || {
            std::fs::create_dir_all(folder)?;
            // Returns at once.
            std::process::Command::new("/usr/bin/open")
                .arg(folder)
                .status()
        };
        report(open().map(drop));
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
