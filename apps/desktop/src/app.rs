use crate::downloads::now_iso;
use crate::hooks::Places;
use crate::hud::{Clicked, Huds, Scene};
use crate::menu::{Action, Menu, Moving, Status, Wardrobe};
use crate::permissions::{Permissions, Picked, Placement, Rules};
use crate::pet::{Pet, Touch, random};
use crate::remote::{self as channels, Channels};
use crate::report;
use crate::roam_area::AreaFile;
use crate::settings::Settings;
use crate::sounds::{Cue, Sounds};
use crate::themes::{Look, Skin, Themes, bundled};
use crate::tools;
use ::channels::remote::Verdict;

mod companions;
mod dashboard;
mod doctor_tab;
mod guide;
mod hosts;
mod performance;
mod programs;
mod quota_rows;
mod recap_tab;
mod replies;
mod settings_window;
mod tantrum;
mod theme_downloads;
mod theme_tabs;
mod told;
mod tools_menu;
mod updates;

use agents::claude::{self, Hook, HookStatus};
use clawd_core::automation::Mode;
use clawd_core::focus::{Gate, Pane, Submit, Target};
use clawd_core::meeting::{Effects, Meeting, World};
use clawd_core::permission::{Request, Route};
use clawd_core::review;
use clawd_core::shortcuts::{Action as Shortcut, Shortcuts};
use clawd_core::{
    Annoyance, Area, Fall, Fence, FenceStatus, FullscreenHide, Hold, Machine, Mini, MiniRules,
    MiniState, Path, PeekMove, ROAM_POINTS_PER_S, Reactions, Roam, SHORTEST_WALK_MS, Screen, Shown,
    Spin, State, Way, selection_to_area, walk_to,
};
use platform::native::{
    AppearanceMonitor, AreaPicker, BubbleChoice, Confirm, CursorMonitor, ExitMonitor, HotKeys,
    KeepAwake, MainThreadBound, MainThreadMarker, PickerText, PowerMonitor, ReopenMonitor, Review,
    SettingsWindow, SpaceMonitor, StatusItem, Timer, WakeMonitor, all_processes, choose_file,
    command_is_held, confirm, cursor_position, fullscreen_on, low_power_mode, offset_minutes,
    on_ac_power, on_main, prefers_portuguese, read_process, reduce_motion, screens, set_text_scale,
    show_alert, show_in_dock, system_is_dark, tmux_clients, tmux_program,
};
use platform::{MenuItem, Rect, Sizing, find_owner, find_owner_of};
use server::{Asked, Permission, Report, Server, Tmux};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
    tantrum: tantrum::Tantrum,
    spin: RefCell<Spin>,
    sounds: Sounds,
    started: Instant,
    timer: Timer,
    /// When the timer fires, in the machine's time.
    wakes_at: Cell<Option<u64>>,
    /// The processes of the sessions, as of the machine's version.
    watched: RefCell<BTreeMap<u32, ExitMonitor>>,
    watched_version: Cell<u64>,
    /// While awake, and in mini mode, which peeks also while asleep.
    cursor: RefCell<Option<CursorMonitor>>,
    /// Do Not Disturb.
    asleep: Cell<bool>,
    /// `None` until the first check, then what it found.
    hook: RefCell<Option<Option<Hook>>>,
    /// Until the next look at the Claude Code hooks, while the app keeps them in order.
    hook_timer: Timer,
    /// How often it repaired them in this run.
    repairs: Cell<u32>,
    /// What the open menu does.
    actions: RefCell<Vec<Action>>,
    status_item: RefCell<Option<StatusItem>>,
    settings_window: RefCell<Option<SettingsWindow>>,
    /// What the rows of its page stand for, by their numbers.
    settings_rows: RefCell<Vec<settings_window::Target>>,
    dashboard: dashboard::DashboardState,
    guide: guide::Guide,
    /// Which tab it shows; kept for the next time.
    settings_tab: Cell<usize>,
    /// Which tool its AI tools tab shows, once picked.
    settings_agent: Cell<Option<usize>>,
    recap_view: RefCell<recap_tab::View>,
    /// Kimi's and DeepSeek's accounts.
    accounts: quota_rows::Accounts,
    /// The themes the Theme tab lists, and what *Animation & sound* shows.
    theme_choices: RefCell<Vec<String>>,
    previews: theme_tabs::Previews,
    anim_slot: RefCell<Option<theme::Slot>>,
    anim_files: RefCell<Vec<String>>,
    /// Until the next tool bubble closes unanswered, when the owner asked for that.
    bubble_timer: Timer,
    server: RefCell<Option<Server>>,
    /// The theme's rules for it, `None` without mini mode.
    mini_rules: Cell<Option<MiniRules>>,
    mini: RefCell<Mini>,
    roam: RefCell<Roam>,
    /// Where free roam may go.
    fence: RefCell<Fence>,
    area_file: AreaFile,
    picker: RefCell<Option<AreaPicker>>,
    /// The mouse drags the pet.
    dragging: Cell<bool>,
    /// A pet let go of in the air falls.
    gravity: Cell<bool>,
    /// In Settings, what is part of gravity shows.
    gravity_open: Cell<bool>,
    sizing: Cell<Sizing>,
    on_top: Cell<bool>,
    fullscreen: Cell<FullscreenHide>,
    /// Asks SkyLight only when the space changes, and only while the options call for it.
    spaces: OnceCell<SpaceMonitor>,
    /// Requests waiting for the owner, one bubble each.
    permissions: RefCell<Permissions>,
    /// Requests that wait for the owner's own check, by id.
    reviews: RefCell<std::collections::HashMap<u64, (Asked, Review)>>,
    /// Telegram, Feishu, Slack, the phone and Discord.
    channels: Channels,
    hosts: hosts::Hosts,
    doctor: doctor_tab::Doctor,
    computer: performance::Computer,
    updates: updates::Updates,
    companions: companions::Companions,
    told: told::TellState,
    huds: RefCell<Huds>,
    /// The limits last read, by machine.
    quota: RefCell<Vec<serde_json::Value>>,
    /// Looks at the cursor while a click keeps the HUD open, and counts the time in it.
    hud_timer: Timer,
    /// The machine's version and whether the pet was there when the HUD was last updated.
    hud_of: Cell<(u64, bool)>,
    /// Hidden from the menu, by the owner or by meeting mode; not saved, as in the original.
    owner_hid_pet: Cell<bool>,
    /// The owner showed the pet while a fullscreen app hid it; until that app leaves.
    shown_over_fullscreen: Cell<bool>,
    /// The global shortcuts, each held under its place in `Shortcut::ALL`.
    hot_keys: OnceCell<HotKeys>,
    shortcuts: RefCell<Shortcuts>,
    /// Meeting mode, timed by the wall clock, which goes on while the Mac sleeps.
    meeting: Cell<Meeting>,
    meeting_timer: Timer,
    woke: OnceCell<WakeMonitor>,
    /// Only while the setting that needs it is on, with what it last found.
    power: RefCell<Option<PowerMonitor>>,
    on_ac: Cell<bool>,
    official: RefCell<theme_downloads::Official>,
    /// The app was opened again while it runs, or one of its links was.
    reopened: OnceCell<ReopenMonitor>,
    /// An installer asks it to close.
    #[cfg(windows)]
    leaves: OnceCell<platform::native::LeaveMonitor>,
    /// Held while an agent works, when the owner asked for it.
    keep_awake: RefCell<Option<KeepAwake>>,
    /// The machine's version when that was last decided.
    awake_of: Cell<u64>,
    /// One terminal focus at a time, as the original.
    focus_gate: RefCell<Gate<Target>>,
    focus_timer: Timer,
    /// Until the date is looked at again, while holidays bring their hat.
    holiday_timer: Timer,
    tmux: Option<PathBuf>,
    /// Permission automation for this run: *everything* is never saved.
    automation: Cell<clawd_core::automation::Mode>,
    /// Shows a theme's dark drawings when the system turns dark.
    appearance: OnceCell<AppearanceMonitor>,
    /// The drag pose lasts until the fall that followed the drag ends.
    drag_pose_held: Cell<bool>,
}

/// For a theme without mini mode, until another theme has it.
const NO_MINI: MiniRules = MiniRules {
    offset_ratio: 0.486,
    peek: clawd_core::Peek {
        offset_ratio: None,
        delay_ms: 0.0,
        duration_ms: 200.0,
    },
    sleep_peek: clawd_core::Peek {
        offset_ratio: None,
        delay_ms: 0.0,
        duration_ms: 200.0,
    },
    has_working: false,
    has_sleep_peek: false,
    enter_ms: 0,
    enter_sleep_ms: 0,
};

/// The app, reachable from other threads.
type Remote = Arc<MainThreadBound<Weak<App>>>;

impl App {
    pub fn start(mtm: MainThreadMarker) -> io::Result<Rc<Self>> {
        let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home folder"))?;
        let places = Places::new(home.clone());
        let own = home.join(".clawd-native");
        let themes = Themes::new(&own);
        let mut settings = Settings::load(own.join("settings.json"));
        platform::set_motion(performance::read_motion(settings.performance()));
        crate::extras::start(&own, settings.extras_choices());
        let active = settings.theme().map(str::to_owned);
        crate::extras::sync_codex_pets(&home, own.join("themes"), active);
        if settings.theme().is_none()
            && let Some(bundled) = bundled()
            && let Err(problem) = themes.install_bundled(&bundled, &now_iso())
        {
            // The guide downloads it instead.
            eprintln!("clawd-native: the pet of the package: {problem}");
        }
        let chosen = themes.first(settings.theme());
        let ready = (chosen.as_deref()).and_then(|id| themes.ready(id, &look_for(&settings, id)));
        // Waits for the conversion with the built-in theme.
        let later = chosen.filter(|_| ready.is_none());
        let skin = ready.unwrap_or_else(Skin::fallback);
        let rules = theme_tabs::rules_for(&settings, &skin.theme);
        let reactions = Reactions::new(skin.theme.reaction_rules(), 0, random);
        let (share, keep, kept) = settings.sizing();
        let mut sizing = Sizing::new(share, keep);
        let pet = Pet::new(
            mtm,
            own.join("pet.json"),
            skin,
            State::Idle.into(),
            settings.flag("allowEdgePinning"),
            |work| {
                sizing = Sizing::restore(share, keep, kept, work);
                sizing.side(work)
            },
        )?;
        if sizing.kept() != kept {
            // The kept size was dropped, or taken from this display.
            report(settings.set_sizing(&sizing));
        }
        let automation = settings.automation();
        let app = Rc::new_cyclic(|this: &Weak<Self>| {
            let weak = this.clone();
            let on_fire = move || {
                if let Some(app) = weak.upgrade() {
                    app.wakes_at.set(None);
                    app.update(Machine::tick);
                }
            };
            let weak = this.clone();
            let on_look = move || {
                if let Some(app) = weak.upgrade() {
                    app.update_hud();
                }
            };
            let weak = this.clone();
            let on_balance = move || {
                if let Some(app) = weak.upgrade() {
                    app.check_balance();
                }
            };
            let weak = this.clone();
            let on_meeting = move || {
                if let Some(app) = weak.upgrade() {
                    app.check_meeting();
                }
            };
            let weak = this.clone();
            let on_focus = move || {
                if let Some(app) = weak.upgrade() {
                    app.focus_due();
                }
            };
            let weak = this.clone();
            let on_holiday = move || {
                if let Some(app) = weak.upgrade() {
                    app.apply_worn();
                }
            };
            let weak = this.clone();
            let on_patrol = move || {
                if let Some(app) = weak.upgrade() {
                    app.patrol_hooks();
                }
            };
            let weak = this.clone();
            let on_dashboard = move || {
                if let Some(app) = weak.upgrade() {
                    app.dashboard_due();
                }
            };
            let weak = this.clone();
            let on_reminder = move || {
                if let Some(app) = weak.upgrade() {
                    app.reminder_due();
                }
            };
            let weak = this.clone();
            let on_companion = move || {
                if let Some(app) = weak.upgrade() {
                    app.companions_due();
                }
            };
            let weak = this.clone();
            let on_overdue = move || {
                if let Some(app) = weak.upgrade() {
                    app.close_overdue_bubbles();
                }
            };
            let weak = this.clone();
            let on_update = move || {
                if let Some(app) = weak.upgrade() {
                    app.updates_due();
                }
            };
            let weak = this.clone();
            let on_tantrum = move || {
                if let Some(app) = weak.upgrade() {
                    app.tantrum_due();
                }
            };
            let notes: Remote = Arc::new(MainThreadBound::new(this.clone(), mtm));
            let channels = Channels::new(&own, move |note| {
                with_app(notes.clone(), move |app| app.channel_note(note));
            });
            Self {
                mtm,
                this: this.clone(),
                channels,
                hosts: hosts::Hosts::default(),
                doctor: doctor_tab::Doctor::default(),
                computer: performance::Computer::default(),
                updates: updates::Updates::new(mtm, on_update),
                told: told::TellState::new(Timer::new(mtm, on_reminder)),
                companions: companions::Companions::new(&own, Timer::new(mtm, on_companion)),
                places: places.clone(),
                wanted: RefCell::new(pet.theme()),
                pet,
                themes,
                settings: RefCell::new(settings),
                machine: RefCell::new(Machine::new(rules, 0)),
                reactions: RefCell::new(reactions),
                spin: RefCell::default(),
                tantrum: tantrum::Tantrum::new(Timer::new(mtm, on_tantrum)),
                sounds: Sounds::new(&own),
                started: Instant::now(),
                timer: Timer::new(mtm, on_fire),
                wakes_at: Cell::default(),
                watched: RefCell::default(),
                watched_version: Cell::default(),
                cursor: RefCell::default(),
                asleep: Cell::new(false),
                hook: RefCell::default(),
                hook_timer: Timer::new(mtm, on_patrol),
                repairs: Cell::default(),
                actions: RefCell::default(),
                status_item: RefCell::default(),
                settings_window: RefCell::default(),
                settings_rows: RefCell::default(),
                settings_tab: Cell::default(),
                settings_agent: Cell::default(),
                recap_view: RefCell::default(),
                accounts: quota_rows::Accounts::new(mtm, on_balance),
                theme_choices: RefCell::default(),
                previews: theme_tabs::Previews::default(),
                anim_slot: RefCell::default(),
                anim_files: RefCell::default(),
                bubble_timer: Timer::new(mtm, on_overdue),
                server: RefCell::default(),
                mini_rules: Cell::new(None),
                mini: RefCell::new(Mini::new(NO_MINI)),
                roam: RefCell::new(Roam::new()),
                fence: RefCell::new(Fence::new()),
                area_file: AreaFile::new(own.join("roam-area.json")),
                picker: RefCell::default(),
                dragging: Cell::new(false),
                gravity: Cell::new(false),
                gravity_open: Cell::new(false),
                sizing: Cell::new(sizing),
                on_top: Cell::new(true),
                fullscreen: Cell::new(FullscreenHide::new(false, true)),
                spaces: OnceCell::new(),
                permissions: RefCell::default(),
                reviews: RefCell::default(),
                huds: RefCell::default(),
                quota: RefCell::default(),
                dashboard: dashboard::DashboardState::new(Timer::new(mtm, on_dashboard)),
                guide: guide::Guide::default(),
                hud_timer: Timer::new(mtm, on_look),
                hud_of: Cell::default(),
                owner_hid_pet: Cell::new(false),
                shown_over_fullscreen: Cell::new(false),
                hot_keys: OnceCell::new(),
                shortcuts: RefCell::default(),
                meeting: Cell::default(),
                meeting_timer: Timer::new(mtm, on_meeting),
                woke: OnceCell::new(),
                power: RefCell::default(),
                on_ac: Cell::new(false),
                official: RefCell::default(),
                reopened: OnceCell::new(),
                #[cfg(windows)]
                leaves: OnceCell::new(),
                keep_awake: RefCell::default(),
                awake_of: Cell::new(u64::MAX),
                focus_gate: RefCell::default(),
                focus_timer: Timer::new(mtm, on_focus),
                holiday_timer: Timer::new(mtm, on_holiday),
                tmux: tmux_program(Some(&home)),
                automation: Cell::new(automation),
                appearance: OnceCell::new(),
                drag_pose_held: Cell::new(false),
            }
        });
        app.mini_rules.set(app.read_mini_rules());
        if let (Some(rules), Some(saved)) = (app.mini_rules.get(), app.settings.borrow().mini()) {
            let size = window_size(app.pet.window());
            let (mini, at) = Mini::restore(rules, saved, size, &app.screens());
            app.mini.replace(mini);
            app.pet.set_mini(Some(app.mini.borrow().edge()));
            app.pet.place_at(at);
            app.update_seam();
        }
        app.roam.borrow_mut().set_on(app.settings.borrow().roams());
        app.gravity.set(app.settings.borrow().gravity());
        app.read_area();
        app.set_asleep(false);

        app.pet.set_menu(app.items(), app.choose());
        let weak = app.this.clone();
        let spaces = SpaceMonitor::new(mtm, move || {
            if let Some(app) = weak.upgrade() {
                app.look_for_fullscreen();
            }
        });
        app.spaces.get_or_init(|| spaces);
        let weak = app.this.clone();
        let appearance = AppearanceMonitor::new(move || {
            if let Some(app) = weak.upgrade() {
                app.appearance_changed();
            }
        });
        app.appearance.get_or_init(|| appearance);
        let (on_top, hides) = {
            let settings = app.settings.borrow();
            (settings.on_top(), settings.hides_in_fullscreen())
        };
        app.apply_on_top(on_top, hides);
        app.apply_tint();
        app.apply_worn();
        let weak = app.this.clone();
        app.pet.on_displays(move || {
            if let Some(app) = weak.upgrade() {
                app.displays_changed();
            }
        });
        let weak = app.this.clone();
        app.pet.on_moved(move || {
            if let Some(app) = weak.upgrade() {
                if app.huds.borrow().is_visible() {
                    app.update_hud();
                }
                app.place_bubbles();
            }
        });
        let weak = app.this.clone();
        app.pet.on_touch(move |touch| {
            if let Some(app) = weak.upgrade() {
                app.touched(touch);
            }
        });
        app.apply_status_item()?;
        let weak = app.this.clone();
        let woke = WakeMonitor::new(mtm, move || {
            if let Some(app) = weak.upgrade() {
                app.hosts.try_now();
                app.check_meeting();
                app.apply_worn();
            }
        });
        app.woke.get_or_init(|| woke);
        app.watch_power();
        app.accounts_changed();
        app.set_activities();
        let weak = app.this.clone();
        let opened = weak.clone();
        let on_reopen = move || {
            if let Some(app) = weak.upgrade() {
                app.show_pet_by_owner(true);
                app.open_dashboard();
            }
        };
        let reopened = ReopenMonitor::new(mtm, on_reopen, move |link| {
            if let Some(app) = opened.upgrade() {
                app.open_link(&link);
            }
        });
        app.reopened.get_or_init(|| reopened);
        #[cfg(windows)]
        {
            let weak = app.this.clone();
            let leaves = platform::native::LeaveMonitor::new(mtm, move || {
                if let Some(app) = weak.upgrade() {
                    app.quit();
                }
            });
            app.leaves.get_or_init(|| leaves);
        }
        if app.settings.borrow().flag("showDock") {
            show_in_dock(mtm, true);
        }
        let weak = app.this.clone();
        let hot_keys = HotKeys::new(mtm, move |number| {
            if let Some(app) = weak.upgrade() {
                app.hot_key(number);
            }
        });
        app.hot_keys.get_or_init(|| hot_keys);
        app.shortcuts.replace(app.settings.borrow().shortcuts());
        app.register_shortcuts();

        set_text_scale(app.settings.borrow().text_scale());
        tools::set_agents(app.settings.borrow().get("agents").clone());
        let limits = app.settings.borrow().limits();
        app.update(|machine, now| machine.set_limits(limits, now));
        let (remote, asks) = (app.remote(), app.remote());
        app.apply_temporary_chats();
        let server = Server::start_with_permissions(
            &home,
            move |report| receive(report, remote.clone()),
            // If the app is gone, the request is dropped, which leaves it to the agent.
            move |event| with_app(asks.clone(), move |app| app.permission(event)),
        )?;
        app.server.replace(Some(server));
        app.programs_changed();
        app.update(Machine::tick);
        app.follow_codex_log(&home);
        app.follow_kiro(&home);
        app.let_codex_start_us();
        app.check_codex_hooks();
        app.configure_channels();
        app.follow_hosts();
        app.companions_changed();
        // The app may have closed with the pet in the air.
        app.start_fall(None);

        if let Some(id) = later {
            app.use_theme(id, false);
        }

        let remote = app.remote();
        let starts = app.settings.borrow().flag("autoStartWithClaude");
        std::thread::spawn(move || {
            let hook = places.check(starts);
            with_app(remote, move |app| {
                app.hook.replace(Some(hook));
                app.patrol_hooks();
                app.show_guide();
            });
        });
        app.begin_updates();
        Ok(app)
    }

    /// Every waiting request goes back to its terminal, and its cards elsewhere close.
    fn leave_requests(&self) {
        self.reviews.borrow_mut().clear();
        let left = self.permissions.borrow_mut().leave_all();
        for id in left {
            self.channels.finish(id, false);
        }
    }

    /// Do Not Disturb.
    pub fn set_asleep(&self, asleep: bool) {
        self.asleep.set(asleep);
        if asleep {
            // Do Not Disturb: the terminal asks instead.
            self.leave_requests();
            self.update_hud();
        }
        self.sync_permission_hotkeys();
        self.follow_cursor();
        let now = self.now();
        self.reactions.borrow_mut().set_do_not_disturb(asleep, now);
        self.update(|machine, now| machine.set_do_not_disturb(asleep, now));
    }

    /// *Wake* from the menu ends a meeting, which wakes the pet if it put it to sleep.
    fn wake_by_owner(&self) {
        let ended = self.end_meeting_by_owner();
        if !ended || self.asleep.get() {
            self.set_asleep(false);
        }
    }

    /// *Show Pet* ends a meeting; *Hide Pet* hides it until shown again.
    fn show_pet_by_owner(&self, visible: bool) {
        if visible {
            self.end_meeting_by_owner();
            // Shown over a fullscreen app too, as the original.
            (self.shown_over_fullscreen).set(self.fullscreen.get().is_hidden());
        }
        self.owner_hid_pet.set(!visible);
        self.apply_visibility();
    }

    /// Holds the shortcuts that are always on, as the original at start.
    fn register_shortcuts(&self) {
        self.hold_shortcut(Shortcut::TogglePet, true);
        self.hold_quick_select();
        self.sync_permission_hotkeys();
    }

    /// Lets go of every combination, while the owner records a new one.
    fn release_shortcuts(&self) {
        for action in Shortcut::ALL {
            self.hold_shortcut(action, false);
        }
    }

    /// Closes the tool bubbles that waited as long as the owner allows, unanswered: the
    /// terminal asks. Never a decision.
    fn close_overdue_bubbles(&self) {
        let (tools, notices) = {
            let settings = self.settings.borrow();
            (settings.bubble_limit(), settings.notice_limit())
        };
        let (due, next) = self.permissions.borrow().overdue(tools, notices);
        for id in &due {
            self.permissions.borrow_mut().leave(*id);
            self.channels.finish(*id, false);
        }
        self.bubble_timer.set(next);
        if !due.is_empty() {
            self.update_hud();
            self.place_bubbles();
        }
    }

    /// Allow and Deny are held only while a tool bubble is on screen, as the original, so
    /// they take nothing from other apps the rest of the time.
    fn sync_permission_hotkeys(&self) {
        let useful = !self.asleep.get()
            && self.settings.borrow().permission_bubbles()
            && self.permissions.borrow().hotkey_target().is_some();
        self.hold_shortcut(Shortcut::PermissionAllow, useful);
        self.hold_shortcut(Shortcut::PermissionDeny, useful);
    }

    fn hold_shortcut(&self, action: Shortcut, wanted: bool) {
        let Some(hot_keys) = self.hot_keys.get() else {
            return;
        };
        let number = shortcut_number(action);
        let accelerator = self.shortcuts.borrow().get(action).cloned();
        match accelerator.filter(|_| wanted) {
            Some(accelerator) => {
                if !hot_keys.register(number, &accelerator) {
                    eprintln!(
                        "clawd-native: {accelerator} is taken; {} is off",
                        action.id()
                    );
                }
            }
            None => hot_keys.unregister(number),
        }
    }

    fn hot_key(&self, number: u32) {
        match Shortcut::ALL.get(number as usize) {
            Some(Shortcut::TogglePet) => self.show_pet_by_owner(self.pet.is_hidden()),
            Some(Shortcut::PermissionAllow) => self.answer_by_hotkey(true),
            Some(Shortcut::PermissionDeny) => self.answer_by_hotkey(false),
            Some(Shortcut::QuickSelectSession) => self.quick_select(),
            None => {}
        }
    }

    /// Answers the newest tool bubble on screen. The app in front keeps the keyboard.
    fn answer_by_hotkey(&self, allow: bool) {
        let target = self.permissions.borrow().hotkey_target();
        if let Some(id) = target {
            self.permission_chosen(id, Picked::Hotkey(allow));
        }
    }

    fn meeting_world(&self) -> World {
        World {
            pet_hidden: self.owner_hid_pet.get(),
            asleep: self.asleep.get(),
            busy: self.mini.borrow().is_leaving(),
        }
    }

    fn start_meeting(&self, minutes: u32) {
        let mut meeting = self.meeting.get();
        let effects = meeting.start(minutes, wall_ms(), self.meeting_world());
        self.meeting.set(meeting);
        self.meeting_changed(effects);
    }

    fn end_meeting(&self) {
        let mut meeting = self.meeting.get();
        let effects = meeting.end(self.meeting_world());
        self.meeting.set(meeting);
        self.meeting_changed(effects);
    }

    /// The owner showed the pet or woke it: that ends a meeting. Returns whether one was on.
    fn end_meeting_by_owner(&self) -> bool {
        let on = self.meeting.get().is_on();
        self.end_meeting();
        on
    }

    /// When its time is up, and on waking, since timers wait while the Mac sleeps.
    fn check_meeting(&self) {
        let mut meeting = self.meeting.get();
        let effects = meeting.check(wall_ms(), self.meeting_world());
        self.meeting.set(meeting);
        self.meeting_changed(effects);
    }

    fn meeting_changed(&self, effects: Option<Effects>) {
        if let Some(effects) = effects {
            if effects.sleep {
                self.set_asleep(true);
            }
            if effects.hide_pet {
                self.owner_hid_pet.set(true);
            }
            if effects.wake {
                self.set_asleep(false);
            }
            if effects.show_pet {
                self.owner_hid_pet.set(false);
            }
            self.apply_visibility();
        }
        let meeting = self.meeting.get();
        let after =
            (meeting.wake_at()).map(|at| Duration::from_millis(at.saturating_sub(wall_ms())));
        self.meeting_timer.set(after);
        let tip = match (meeting.ends_at(), self.portuguese()) {
            (Some(at), false) => format!("Clawd: meeting mode until {}", clock_time(at)),
            (Some(at), true) => format!("Clawd: modo reunião até {}", clock_time(at)),
            (None, _) => "Clawd Native".into(),
        };
        if let Some(item) = &*self.status_item.borrow() {
            item.set_tool_tip(self.mtm, &tip);
        }
    }

    /// Turned on, the bubbles that wait go away without an answer, as in the original.
    fn hide_bubbles(&self, hidden: bool) {
        report(self.settings.borrow_mut().set_bubbles_hidden(hidden));
        if hidden {
            self.leave_requests();
            self.update_hud();
        }
        self.place_bubbles();
    }

    /// *Ask every time* at once; the others after the original's warning, unless the owner
    /// said not to warn again.
    fn choose_automation(&self, mode: Mode) {
        if mode == self.automation.get() {
            return;
        }
        if mode == Mode::Off || self.settings.borrow().automation_warning_dismissed(mode) {
            self.set_automation(mode);
            return;
        }
        let weak = self.this.clone();
        let question = automation_warning(mode, self.portuguese());
        confirm(self.mtm, question, move |confirmed, ticked| {
            let Some(app) = weak.upgrade() else { return };
            if !confirmed {
                return;
            }
            if ticked {
                report(app.settings.borrow_mut().dismiss_automation_warning(mode));
            }
            app.set_automation(mode);
            app.refresh_settings();
        });
    }

    fn set_automation(&self, mode: Mode) {
        self.automation.set(mode);
        report(self.settings.borrow_mut().set_automation(mode));
    }

    /// Keeps the Mac awake while an agent works, when the owner asked for it.
    fn keep_awake_if_working(&self) {
        let wanted =
            self.settings.borrow().keeps_awake() && self.machine.borrow().snapshot().in_progress();
        let mut held = self.keep_awake.borrow_mut();
        if wanted && held.is_none() {
            *held = KeepAwake::new("Clawd Native: an agent is working");
        } else if !wanted {
            held.take();
        }
    }

    /// Watches the cursor only while something uses it.
    fn follow_cursor(&self) {
        let wanted = !self.asleep.get() || self.mini.borrow().is_on();
        if wanted == self.cursor.borrow().is_some() {
            return;
        }
        let weak = self.this.clone();
        let monitor = wanted.then(|| {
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
    }

    fn now(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// The only way to change the machine: shows the result and plans the next wake-up.
    fn update(&self, change: impl FnOnce(&mut Machine, u64) -> Option<Shown>) {
        let now = self.now();
        let shown = change(&mut self.machine.borrow_mut(), now);
        let version = self.machine.borrow().version();
        if self.awake_of.replace(version) != version {
            self.keep_awake_if_working();
            self.dashboard.keep_modes(&self.machine.borrow().snapshot());
        }
        match shown {
            Some(shown) => (self.reactions.borrow_mut()).state_changed(shown.state, now),
            None => self.reactions.borrow_mut().tick(now),
        }
        self.refresh(shown, now);
    }

    fn touched(&self, touch: Touch) {
        let now = self.now();
        match touch {
            Touch::Drag(_) => self.dragging.set(true),
            Touch::DragEnd(_) => self.dragging.set(false),
            Touch::Wall => return self.annoyed(Annoyance::Wall),
            Touch::Click(_) | Touch::RightClick => {}
        }
        match touch {
            Touch::Drag(_) => self.end_walk(Hold::Held, now),
            Touch::Click(_) => self.end_walk(Hold::Blocked, now),
            Touch::DragEnd(_) | Touch::RightClick | Touch::Wall => {}
        }
        if self.mini.borrow().is_on() {
            // A click brings the pet back; it cannot be dragged there.
            if matches!(touch, Touch::Click(_)) {
                self.leave_mini();
            }
            return;
        }
        if matches!(touch, Touch::Click(_)) && command_is_held() {
            return self.open_dashboard();
        }
        if matches!(touch, Touch::Click(_)) && self.sulks() {
            return;
        }
        if matches!(touch, Touch::Click(_)) {
            self.annoyed(Annoyance::Click);
            self.huds.borrow_mut().open(now);
            self.update_hud();
        }
        {
            let mut reactions = self.reactions.borrow_mut();
            match touch {
                Touch::Click(side) => reactions.click(side, now),
                Touch::Drag(side) => reactions.drag(side, now),
                // Below, once it is known whether the pet falls.
                Touch::DragEnd(_) | Touch::Wall => {}
                Touch::RightClick => reactions.forget_clicks(),
            }
        }
        if let Touch::DragEnd(throw) = touch {
            // Thrown at the display beside, it goes there instead of hiding at the edge.
            if !self.leaves_display(throw) {
                self.drop_into_mini();
            }
            if !self.mini.borrow().is_on() {
                // It may have been dragged onto a display of another size.
                self.fit_side();
            }
            let falls = !self.mini.borrow().is_on() && self.start_fall(throw);
            if falls {
                self.drag_pose_held.set(true);
            } else {
                self.reactions.borrow_mut().drag_end(now);
            }
            self.look_for_fullscreen();
        }
        self.refresh(None, now);
    }

    fn cursor_moved(&self, cursor: [f64; 2]) {
        let now = self.now();
        let peek = {
            let mut mini = self.mini.borrow_mut();
            let on = mini.is_on();
            on.then(|| mini.hover(self.pet.is_under(cursor), now))
                .flatten()
        };
        if let Some(peek) = peek {
            self.peek(peek);
        }
        if self.asleep.get() {
            // The cursor is only watched for mini mode then.
            self.refresh(None, now);
            return;
        }
        self.reactions.borrow_mut().cursor_moved(now);
        self.update(Machine::on_cursor);
        if self.settings.borrow().flag("eyeTrackingEnabled") {
            self.pet.look(cursor);
        }
        let mut spin = self.spin.borrow_mut();
        if self.pet.shown().state != State::Idle || !self.pet.rests_as_drawn() {
            spin.start_over();
        } else if spin.moved(self.pet.distance(cursor), now) {
            drop(spin);
            self.update(Machine::on_dizzy);
        }
    }

    /// Shows what changed, and plans the next wake-up.
    fn refresh(&self, shown: Option<Shown>, now: u64) {
        let state = shown.unwrap_or_else(|| self.pet.shown());
        let (mini, peek) = {
            let mut mini = self.mini.borrow_mut();
            mini.set_machine(state.state);
            let back = mini.set_dnd(self.asleep.get());
            let peek = mini.tick(now).or(back);
            (mini.shown(now), peek)
        };
        if let Some(peek) = peek {
            self.peek(peek);
        }
        self.roam_step(state.state, now);
        let in_mini = self.mini.borrow().is_on();
        let over = (self.reactions.borrow().file())
            .filter(|_| !in_mini)
            .map(str::to_owned);
        let appears = shown.filter(|shown| shown.state != self.pet.shown().state);
        if let Some(shown) = appears {
            self.channels.visual(shown.state.name());
        }
        if let Some(cue) = appears.and_then(|shown| Cue::of(shown.state)) {
            self.play(cue, now);
        }
        if shown.is_some()
            || !self.pet.is_over(over.as_deref())
            || self.pet.mini() != mini
            || self.pet.walk_changed()
        {
            let result = self.pet.show(state, over, mini);
            if result.is_err() {
                // Otherwise it would be tried again with every move of the cursor.
                self.reactions.borrow_mut().state_changed(state.state, now);
            }
            report(result);
        }
        let rests = self.pet_rests(&self.pet);
        self.hold_activities(now);
        let (wake, version) = {
            let machine = self.machine.borrow();
            let reactions = self.reactions.borrow().next_wake();
            // One more, because `now` has no fractions.
            let rests = rests.map(|left| now + left.as_millis() as u64 + 1);
            let mini = self.mini.borrow().next_wake();
            let roam = self.roam.borrow().next_wake();
            let wakes = [machine.next_wake(), reactions, rests, mini, roam];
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
            self.tell_channels();
            self.show_dashboard();
        }
        if self.hud_of.get() != (version, self.pet_is_there()) {
            self.update_hud();
        }
        self.sync_companions();
    }

    /// Lets a pet stand still where that saves power. Returns how long until then.
    pub(super) fn pet_rests(&self, pet: &Pet) -> Option<Duration> {
        let settings = self.settings.borrow();
        let saves = settings.flag("lowPowerIdleMode") || low_power_mode();
        let sleep_plays = settings.flag("deepSleepAnimationOnAc") && self.on_ac.get();
        pet.rest(saves, sleep_plays)
    }

    /// Deep sleep may go on moving while the Mac is plugged in, if the owner asked for that.
    pub(super) fn watch_power(&self) {
        if !self.settings.borrow().flag("deepSleepAnimationOnAc") {
            self.power.take();
        } else if self.power.borrow().is_none() {
            let weak = self.this.clone();
            let monitor = PowerMonitor::new(self.mtm, move || {
                if let Some(app) = weak.upgrade() {
                    app.on_ac.set(on_ac_power());
                    app.refresh(None, app.now());
                    app.companions_due();
                }
            });
            self.on_ac.set(monitor.is_some() && on_ac_power());
            self.power.replace(monitor);
        }
        self.refresh(None, self.now());
    }

    /// Nothing plays on its own over work, a question, the owner's hand, or out of sight.
    fn hold_activities(&self, now: u64) {
        let wait = self.pet.rests()
            || self.pet.is_hidden()
            || self.dragging.get()
            || self.pet.is_falling()
            || self.mini.borrow().is_on()
            || self.machine.borrow().snapshot().in_progress()
            || !self.permissions.borrow().is_empty();
        self.reactions.borrow_mut().hold_activities(wait, now);
    }

    pub(super) fn set_activities(&self) {
        let now = self.now();
        let pace = self.settings.borrow().activities();
        self.reactions.borrow_mut().set_pace(pace, now);
        self.refresh(None, now);
    }

    /// The agent's tests passed or failed. Nobody watches a `headless` session.
    fn tests_ended(&self, passed: bool, headless: bool) {
        let in_the_way = headless
            || self.asleep.get()
            || self.dragging.get()
            || self.pet.is_hidden()
            || self.mini.borrow().is_on();
        if self.settings.borrow().flag("testReactionsEnabled") && !in_the_way {
            self.pet.react_to_tests(passed);
        }
    }

    fn tell_channels(&self) {
        let offset = wall_ms().saturating_sub(self.now());
        (self.channels).sessions(&self.sessions_named().sessions, offset);
    }

    /// The owner gave a session another name.
    fn sessions_renamed(&self) {
        self.tell_channels();
        self.update_hud();
    }

    fn play(&self, cue: Cue, now: u64) {
        if !self.asleep.get() && !self.settings.borrow().is_muted() {
            let (skin, settings) = (self.pet.skin(), self.settings.borrow());
            let picked = settings.picked_sound(&skin.theme.id, cue.name());
            let picked = picked.map(|(file, _)| file);
            (self.sounds).play(cue, &skin, picked, settings.volume(), now);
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
            let asleep = app.asleep.get();
            let hooks = app.hook_status();
            let muted = app.settings.borrow().is_muted();
            let themes = app.themes.list();
            let theme = app.pet.theme();
            let pet = window_size(app.pet.window());
            let fits = |work: [f64; 4]| pet[0] <= work[2] && pet[1] <= work[3];
            let screens = app.screens();
            let bounds: Vec<Rect> = screens.iter().map(|screen| rect(screen.bounds)).collect();
            let frame = rect(app.pet.window());
            let moving = Moving {
                mini: (app.mini_allowed()).map(|_| app.mini.borrow().is_on()),
                roams: app.roam.borrow().is_on(),
                gravity: app.gravity.get(),
                throws_across: app.settings.borrow().throws_across(),
                size: app.sizing.get().share(),
                keep_size: app.sizing.get().keeps(),
                displays: bounds.iter().map(|b| [b.w, b.h]).collect(),
                on_top: app.on_top.get(),
                hides_in_fullscreen: app.settings.borrow().hides_in_fullscreen(),
                tint: {
                    let skin = app.pet.skin();
                    let tint = app.settings.borrow().tint(&skin.theme.id);
                    skin.theme.tints.then_some(tint)
                },
                wardrobe: {
                    let theme = app.pet.skin().theme;
                    let settings = app.settings.borrow();
                    Wardrobe {
                        hats: theme.accessories.is_some(),
                        mouth: theme.mouth_accessories.is_some(),
                        worn: settings.worn(&theme.id),
                        holidays: settings.wears_for_holidays(&theme.id),
                    }
                },
                variants: app.pet.skin().theme.variants,
                variant: app.pet.skin().theme.variant,
                appearance: {
                    let skin = app.pet.skin();
                    let look = app.settings.borrow().appearance(&skin.theme.id);
                    app.themes.has_dark(&skin).then_some(look)
                },
                on_display: platform::nearest_display(frame, &bounds).unwrap_or(0),
                can_choose_area: app.pet_screen().is_some_and(|screen| fits(screen.work)),
                has_area: matches!(app.fence.borrow().status(), FenceStatus::On(_)),
            };
            let status = Status {
                asleep,
                muted,
                portuguese: app.portuguese(),
                meeting_until: app.meeting.get().ends_at().map(clock_time),
                bubbles_hidden: app.settings.borrow().bubbles_hidden(),
                automation: app.automation.get(),
                pet_hidden: app.owner_hid_pet.get(),
            };
            let node = app.hook.borrow().clone().flatten().map(|hook| hook.node);
            let tools = tools::tools(&app.places.home, node.as_deref());
            let menu = Menu::build(&status, themes, &theme, hooks.as_ref(), &tools, moving);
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
                Some(Action::Wake) => app.wake_by_owner(),
                Some(Action::Meeting(minutes)) => app.start_meeting(minutes),
                Some(Action::EndMeeting) => app.end_meeting(),
                Some(Action::HideBubbles(hidden)) => app.hide_bubbles(hidden),
                Some(Action::Automation(mode)) => app.choose_automation(mode),
                Some(Action::ShowPet(visible)) => app.show_pet_by_owner(visible),
                Some(Action::Mute(muted)) => {
                    report(app.settings.borrow_mut().set_muted(muted));
                }
                Some(Action::Roam(on)) => app.set_roams(on),
                Some(Action::ChooseArea) => app.choose_area(),
                Some(Action::Gravity(on)) => app.set_gravity(on),
                Some(Action::ThrowAcross(on)) => report(app.set_throws_across(on)),
                Some(Action::Size(percent)) => {
                    app.change_size(|sizing, work| sizing.set_share(f64::from(percent), work));
                }
                Some(Action::KeepSize(on)) => {
                    app.change_size(|sizing, work| sizing.set_keep(on, work));
                }
                Some(Action::SendToDisplay(at)) => app.send_to_display(at),
                Some(Action::BringToPrimary) => {
                    // Wanting the pet back on screen ends a meeting, as in the original.
                    if app.owner_hid_pet.get() && !app.mini.borrow().is_on() {
                        app.show_pet_by_owner(true);
                    }
                    app.send_to_display(0);
                }
                Some(Action::OnTop(on)) => {
                    let hides = app.settings.borrow().hides_in_fullscreen();
                    report(app.settings.borrow_mut().set_on_top(on, hides));
                    app.apply_on_top(on, hides);
                }
                Some(Action::Tint(tint)) => {
                    let id = app.pet.skin().theme.id;
                    report(app.settings.borrow_mut().set_tint(&id, tint));
                    app.apply_tint();
                }
                Some(Action::Wear(on_head, accessory)) => app.wear(on_head, accessory),
                Some(Action::HolidayHats(on)) => {
                    let id = app.pet.theme();
                    report(app.settings.borrow_mut().set_wears_for_holidays(&id, on));
                    app.apply_worn();
                }
                Some(Action::HideInFullscreen(hides)) => {
                    report(
                        app.settings
                            .borrow_mut()
                            .set_on_top(app.on_top.get(), hides),
                    );
                    app.apply_on_top(app.on_top.get(), hides);
                }
                Some(Action::RemoveArea) => {
                    report(app.area_file.remove());
                    app.read_area();
                }
                Some(Action::Mini(true)) => app.walk_into_mini(),
                Some(Action::Mini(false)) => app.leave_mini(),
                Some(Action::UseTheme(id)) => app.use_theme(id, true),
                Some(Action::ExplainTheme(id)) => app.explain_theme(&id),
                Some(Action::Variant(variant)) => {
                    let id = app.pet.theme();
                    report(app.settings.borrow_mut().set_variant(&id, &variant));
                    app.use_theme(id, true);
                }
                Some(Action::Appearance(look)) => {
                    let id = app.pet.theme();
                    report(app.settings.borrow_mut().set_appearance(&id, look));
                    app.use_theme(id, true);
                }
                Some(Action::ImportTheme) => app.import_theme(),
                Some(Action::OpenThemesFolder) => app.open_themes_folder(),
                Some(Action::InstallHooks) => app.install_hooks(),
                Some(Action::RemoveHooks) => app.remove_hooks(),
                Some(Action::ExplainHooks) => app.explain_hooks(),
                Some(Action::Connect(agent)) => app.connect_tool(agent),
                Some(Action::Disconnect(agent)) => app.disconnect_tool(agent),
                Some(Action::ExplainTool(agent)) => app.explain_tool(&agent),
                Some(Action::Doctor) => app.open_settings_at(Some("doctor")),
                Some(Action::OpenDashboard) => app.open_dashboard(),
                Some(Action::OpenSettings) => app.open_settings(),
                Some(Action::Quit) => app.quit(),
                None => {}
            }
            app.refresh_settings();
        }
    }

    /// Shows a theme as soon as it is converted. `chosen` is whether the user just asked for it:
    /// then it is remembered, and a problem is explained.
    fn use_theme(&self, id: String, chosen: bool) {
        self.wanted.replace(id.clone());
        let look = look_for(&self.settings.borrow(), &id);
        if let Some(skin) = self.themes.ready(&id, &look) {
            self.theme_prepared(&id, Ok(skin), chosen);
            return;
        }
        let (themes, remote) = (self.themes.clone(), self.remote());
        std::thread::spawn(move || {
            let result = themes.prepare(&id, &look);
            with_app(remote, move |app| app.theme_prepared(&id, result, chosen));
        });
    }

    fn theme_prepared(&self, id: &str, result: Result<Skin, String>, chosen: bool) {
        // Another one was chosen in the meantime.
        if *self.wanted.borrow() != id {
            return;
        }
        let shown = result.and_then(|skin| {
            let rules = theme_tabs::rules_for(&self.settings.borrow(), &skin.theme);
            let rules = (rules, skin.theme.reaction_rules());
            self.pet.set_skin(skin).map_err(|error| error.to_string())?;
            Ok(rules)
        });
        match shown {
            Ok((rules, reactions)) => {
                self.theme_changed_mini();
                // Another skin ends a fall, and its feet may be higher.
                self.start_fall(None);
                self.apply_tint();
                self.update_hud();
                let now = self.now();
                self.reactions.borrow_mut().set_rules(reactions, now);
                self.apply_worn();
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
        self.refresh_settings();
    }

    fn explain_theme(&self, id: &str) {
        if let Some(problem) = (self.themes.list().into_iter())
            .find(|theme| theme.id == id)
            .and_then(|theme| theme.problem)
        {
            show_alert(self.mtm, "This theme cannot be used", &problem);
        }
    }

    /// The system turned light or dark: a theme that follows it changes drawings.
    fn appearance_changed(&self) {
        self.dress_companions();
        let skin = self.pet.skin();
        self.update_hud();
        let follows =
            self.settings.borrow().appearance(&skin.theme.id) == theme::Appearance::System;
        if follows && self.themes.has_dark(&skin) {
            self.use_theme(skin.theme.id, false);
        }
    }

    /// Asks for a `.zip`, unpacks it into the themes folder and shows it.
    fn import_theme(&self) {
        let (themes, remote) = (self.themes.clone(), self.remote());
        choose_file(
            self.mtm,
            "Choose a theme package (.zip)",
            &["zip"],
            move |zip| {
                std::thread::spawn(move || {
                    let result = theme::import_zip(&zip, &themes.folder);
                    with_app(remote, move |app| match result {
                        Ok(imported) => app.use_theme(imported.id, true),
                        Err(problem) => show_alert(app.mtm, "The theme was not imported", &problem),
                    });
                });
            },
        );
    }

    fn open_themes_folder(&self) {
        self.open_folder(&self.themes.folder);
    }

    fn install_hooks(&self) {
        let (places, remote) = (self.places.clone(), self.remote());
        let starts = self.settings.borrow().flag("autoStartWithClaude");
        std::thread::spawn(move || {
            let result = places.install(starts);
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

    /// With the owner's leave, repairs the Claude Code hooks they had installed, when another
    /// program or a new version left them incomplete. Never installs them.
    fn patrol_hooks(&self) {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(300);
        /// Something keeps changing them back: the owner has to look.
        const MOST: u32 = 3;
        if !self.settings.borrow().manages_hooks() || !tools::is_followed("claude-code") {
            self.hook_timer.set(None);
            return;
        }
        self.hook_timer.set(Some(EVERY));
        if self.hook_status() != Some(HookStatus::Partial) || self.repairs.get() >= MOST {
            return;
        }
        self.repairs.set(self.repairs.get() + 1);
        self.repair_hooks(|_, repaired| {
            if let Err(error) = repaired {
                eprintln!("clawd-native: the hooks were not repaired: {error}");
            }
        });
    }

    /// Repairs the hooks if they are there, off the main thread; `then` gets whether they were.
    fn repair_hooks(&self, then: impl FnOnce(&App, io::Result<bool>) + Send + 'static) {
        let starts = self.settings.borrow().flag("autoStartWithClaude");
        self.repair_hooks_as(starts, then);
    }

    fn repair_hooks_as(
        &self,
        starts: bool,
        then: impl FnOnce(&App, io::Result<bool>) + Send + 'static,
    ) {
        let (places, remote) = (self.places.clone(), self.remote());
        std::thread::spawn(move || {
            let repaired = places.repair(starts);
            with_app(remote, move |app| {
                let repaired = repaired.map(|hook| {
                    let there = hook.is_some();
                    if there {
                        app.hook.replace(Some(hook));
                    }
                    there
                });
                then(app, repaired);
            });
        });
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
        // Keeps the window's place.
        if let Some(window) = &*self.settings_window.borrow() {
            window.close();
        }
        self.close_dashboard();
        self.close_guide();
        // The process ends without running `Drop`.
        self.reviews.borrow_mut().clear();
        self.server.replace(None);
        platform::native::quit(self.mtm);
    }

    fn screens(&self) -> Vec<Screen> {
        let screens = screens(self.mtm).into_iter();
        screens
            .map(|(bounds, work)| Screen {
                bounds: area(bounds),
                work: area(work),
            })
            .collect()
    }

    /// With the length of the theme's entry drawings.
    fn read_mini_rules(&self) -> Option<MiniRules> {
        let skin = self.pet.skin();
        let mut rules = skin.theme.mini_rules()?;
        let length = |state: MiniState| {
            let file = skin.theme.mini_files(state).first()?;
            self.pet.length_of(file).map(|ms| ms.round() as u64)
        };
        rules.enter_ms = length(MiniState::Enter).unwrap_or(rules.enter_ms);
        rules.enter_sleep_ms = length(MiniState::EnterSleep).unwrap_or(rules.enter_sleep_ms);
        Some(rules)
    }

    fn set_roams(&self, on: bool) {
        report(self.settings.borrow_mut().set_roams(on));
        let now = self.now();
        if self.roam.borrow_mut().set_on(on) {
            self.walk_stopped(now);
        }
        self.refresh(None, now);
    }

    /// Starts or ends a walk of free roam, as things allow.
    fn roam_step(&self, state: State, now: u64) {
        let hold = if self.dragging.get() || self.pet.is_falling() {
            Hold::Held
        } else if self.mini.borrow().is_on()
            || self.pet.is_hidden()
            || state != State::Idle
            || self.asleep.get()
            || self.reactions.borrow().file().is_some()
        {
            Hold::Blocked
        } else {
            Hold::Free
        };
        let stops = self.roam.borrow_mut().allow(hold, now);
        if stops {
            self.pet.stop_moving();
            self.walk_stopped(now);
        }
        // Something else moved the pet: a new display, another theme.
        let walking = self.roam.borrow().is_walking();
        if walking && !self.pet.is_moving() {
            self.roam.borrow_mut().arrived(now);
            self.walk_stopped(now);
        }
        if self.roam.borrow().is_due(now) {
            self.start_walk(now);
        }
    }

    /// The display the middle of the pet is on, or the first one.
    fn pet_screen(&self) -> Option<Screen> {
        let [x, y, w, h] = self.pet.window();
        let middle = [x + w / 2.0, y + h / 2.0];
        let screens = self.screens();
        let inside = |screen: &&Screen| {
            let [sx, sy, sw, sh] = screen.bounds;
            (sx..sx + sw).contains(&middle[0]) && (sy..sy + sh).contains(&middle[1])
        };
        screens.iter().find(inside).or(screens.first()).copied()
    }

    fn read_area(&self) {
        let mut text = String::new();
        let read = self.area_file.read(&mut text);
        self.fence.borrow_mut().read(read);
    }

    fn start_walk(&self, now: u64) {
        // Whatever left it in the air, a pet with gravity falls instead of walking there.
        if self.start_fall(None) {
            return self.roam.borrow_mut().start(None, now);
        }
        let [x, y] = self.pet.window_at();
        // Read before each walk: another program may change the file.
        self.read_area();
        let area = self.fence.borrow().status().walk_area();
        let work = self.pet_screen().map(|screen| screen.work);
        let one_axis = self.settings.borrow().flag("roamConstrainAxis");
        let to = match (work, area) {
            (Some(work), Some(area)) => {
                // With gravity, along the floor only.
                let way = match (self.gravity.get(), one_axis) {
                    (true, _) => Way::Floor,
                    (_, true) => Way::OneAxis,
                    _ => Way::Free,
                };
                // The body, not the window: that one has empty space around it.
                let body = self.pet.standing_body();
                walk_to(self::area(body), work, way, area, random)
                    // What does not change stays exactly as it is, so the walk keeps its line.
                    .map(|[to_x, to_y]| [x + (to_x - body.x), y + (to_y - body.y)])
            }
            // Before the area is known, no walk.
            _ => None,
        };
        self.roam.borrow_mut().start(to, now);
        let Some(to) = to else { return };
        self.pet.set_walk(Some(to[0] < x));
        self.reactions.borrow_mut().hold(true, now);
        let weak = self.this.clone();
        self.pet.go(
            |from, at| Path::walk(from, to, at, ROAM_POINTS_PER_S, SHORTEST_WALK_MS),
            move || {
                if let Some(app) = weak.upgrade() {
                    let now = app.now();
                    app.roam.borrow_mut().arrived(now);
                    app.walk_stopped(now);
                    app.pet.save_place();
                    app.refresh(None, now);
                }
            },
        );
    }

    /// A permission request arrived, or the agent stopped waiting for one.
    fn permission(&self, event: Permission) {
        match event {
            Permission::Asked(asked) => {
                tools::note_arrival(asked.request.agent.as_deref().unwrap_or("claude-code"));
                self.asked(*asked, None);
            }
            Permission::Withdrawn(id) => {
                self.reviews.borrow_mut().remove(&id);
                self.permissions.borrow_mut().withdraw(id);
                self.channels.finish(id, false);
            }
        }
        self.bubbles_changed();
    }

    /// Decides a request or shows its bubble. `review` is what the owner's own check said.
    fn asked(&self, asked: Asked, review: Option<review::Verdict>) {
        if self.nobody_watches(&asked.request) {
            return asked.reply.leave();
        }
        let weak = self.this.clone();
        let on_choice = move |id: u64, choice: Picked| {
            if let Some(app) = weak.upgrade() {
                app.permission_chosen(id, choice);
            }
        };
        let rules = Rules {
            // An agent whose bubbles are off is left to its terminal, as while asleep.
            asleep: self.asleep.get()
                || !tools::asks_here(asked.request.agent.as_deref().unwrap_or("claude-code")),
            bubbles: self.settings.borrow().permission_bubbles(),
            portuguese: self.portuguese(),
            automation: self.automation_for(&asked.request),
            reminder: self.settings.borrow().destructive_reminder(),
            from: crate::permissions::from(
                asked.request.agent.as_deref(),
                self.host_of(&asked.request.session).as_deref(),
            ),
            trust: self.is_certain(&asked.request),
            review,
            skin: Some(self.pet.skin()),
        };
        let (id, request) = (asked.id, asked.request.clone());
        let far = Permissions::may_go_far(&request, &rules) && self.channels.can_decide();
        if rules.review.is_none()
            && !far
            && let Some(command) = self.settings.borrow().review_command()
            && crate::permissions::wants_review(&request, &rules)
        {
            return self.start_review(asked, command);
        }
        let route = if far {
            self.permissions.borrow_mut().wait_far(asked);
            Route::Ask
        } else {
            (self.permissions.borrow_mut()).ask(self.mtm, asked, &rules, on_choice)
        };
        if route == Route::Ask {
            let snapshot = self.sessions_named();
            let view = snapshot.sessions.iter().find(|s| s.id == request.session);
            self.channels.asked(
                id,
                &request,
                view,
                (
                    crate::permissions::held(&request, &rules),
                    crate::permissions::held_by_review(&request, &rules)
                        .map(|verdict| verdict.note),
                ),
                far,
            );
        }
        self.close_overdue_bubbles();
    }

    /// Its session runs without a window, so a bubble would only make it wait: the agent decides,
    /// as it does without this app. Codex's helpers ask for the conversation the owner sees.
    fn nobody_watches(&self, request: &Request) -> bool {
        request.agent.as_deref() != Some("codex")
            && (self.machine.borrow().snapshot().sessions.iter())
                .any(|session| session.id == request.session && session.headless)
    }

    /// Asks the owner's own check first; the request comes back to [`Self::asked`] with its
    /// verdict, and is decided by the rules of that moment.
    fn start_review(&self, asked: Asked, command: review::Command) {
        let (id, request) = (asked.id, &asked.request);
        let snapshot = self.machine.borrow().snapshot();
        let view = snapshot.sessions.iter().find(|s| s.id == request.session);
        let payload = clawd_core::review::payload(
            &request.tool,
            &request.input,
            request.agent.as_deref().unwrap_or("claude-code"),
            &request.session,
            view.and_then(|view| view.cwd.as_deref())
                .unwrap_or_default(),
        );
        let remote = self.remote();
        let running = platform::native::review(command, payload, move |verdict| {
            with_app(remote, move |app| {
                // Gone when the agent stopped waiting, or on Do Not Disturb.
                let waited = app.reviews.borrow_mut().remove(&id);
                if let Some((asked, _)) = waited {
                    app.asked(asked, Some(verdict));
                    app.bubbles_changed();
                }
            });
        });
        self.reviews.borrow_mut().insert(id, (asked, running));
    }

    /// The bubbles that wait changed: they take their places, and the HUD and pets hear of it.
    fn bubbles_changed(&self) {
        self.update_hud();
        self.place_bubbles();
        self.sync_companions();
    }

    fn permission_chosen(&self, id: u64, choice: Picked) {
        let trusts = self.permissions.borrow().trusts(id, &choice);
        if let Some(session) = trusts {
            return self.trust_session(session, move |app, trusted| {
                if !trusted {
                    app.permissions.borrow().open_again(id);
                    return;
                }
                let allow = Picked::Button(BubbleChoice::Allow);
                app.permission_chosen(id, allow);
            });
        }
        if !matches!(choice, Picked::Remote(_)) {
            self.channels.finish(id, true);
        }
        let terminal = self.permissions.borrow_mut().choose(id, choice);
        self.bubbles_changed();
        if let Some(session) = terminal {
            self.focus_session(&session);
        }
    }

    /// A channel's note: its first decision answers the bubble.
    fn channel_note(&self, note: ::channels::hub::Note) {
        use ::channels::hub::Note;
        if let Note::Tested { channel, result } = &note {
            let result = result.as_ref().err().map_or("OK", String::as_str);
            show_alert(self.mtm, channels::name(*channel), result);
        }
        if matches!(note, Note::Status { .. }) {
            self.refresh_settings();
        }
        if let Note::Reply { session, text } = note {
            return self.reply_to(session, text);
        }
        match self.channels.note(note) {
            Some((id, Verdict::Apply(outcome))) => {
                self.permission_chosen(id, Picked::Remote(outcome));
            }
            // Only the channels had it, and none decided: the terminal asks.
            Some((id, Verdict::Leave)) => self.permissions.borrow_mut().leave(id),
            _ => {}
        }
    }

    /// Brings the session's terminal forward, as *Go to Terminal* and the HUD's rows do.
    fn focus_session(&self, id: &str) {
        let snapshot = self.machine.borrow().snapshot();
        let Some(session) = snapshot.sessions.iter().find(|session| session.id == id) else {
            return;
        };
        let Some(target) = session.focus.clone() else {
            return;
        };
        let key = format!("{}|{id}", session.agent);
        let submit = self
            .focus_gate
            .borrow_mut()
            .request(&key, target, self.now());
        match submit {
            Submit::Run(target) => self.start_focus(target),
            Submit::Queued => self.arm_focus_timer(),
            Submit::Dropped => {}
        }
    }

    fn start_focus(&self, target: Target) {
        let remote = self.remote();
        let done = move || with_app(remote, App::focus_done);
        platform::native::focus(target, self.tmux.clone(), done);
    }

    fn focus_done(&self) {
        let next = self.focus_gate.borrow_mut().finished(self.now());
        next.into_iter().for_each(|target| self.start_focus(target));
        self.arm_focus_timer();
    }

    fn focus_due(&self) {
        let next = self.focus_gate.borrow_mut().due(self.now());
        next.into_iter().for_each(|target| self.start_focus(target));
        self.arm_focus_timer();
    }

    fn arm_focus_timer(&self) {
        let wake = self.focus_gate.borrow().wake_at();
        let after = wake.map(|at| Duration::from_millis(at.saturating_sub(self.now())));
        self.focus_timer.set(after);
    }

    /// On screen and not in mini mode.
    fn pet_is_there(&self) -> bool {
        !self.pet.is_hidden() && !self.mini.borrow().is_on()
    }

    /// The HUD and the badge, after anything they show or stand on changed.
    fn update_hud(&self) {
        let Some(work) = self.pet.work_area() else {
            return;
        };
        let snapshot = self.sessions_named();
        let pet_there = self.pet_is_there();
        self.hud_of.set((snapshot.version, pet_there));
        let (pet, body) = self.pet.standing_on_screen();
        let scene = {
            let settings = self.settings.borrow();
            let (enabled, pinned) = settings.hud();
            Scene {
                sessions: &snapshot.sessions,
                now: self.now(),
                pet_there,
                pet,
                body,
                clicks: self.pet.body_on_screen(),
                work,
                cursor: cursor_position(self.mtm),
                on_top: self.on_top.get(),
                enabled,
                pinned,
                badge: settings.attention_badge(),
                hide: settings.hidden_chats(),
                options: settings.hud_options(self.portuguese()),
                scale: settings.text_scale(),
                coins: self.quota_coins(&settings),
                remaining: settings.get("quotaRingDisplayMode") == "remaining",
            }
        };
        let (weak, badge) = (self.this.clone(), self.this.clone());
        let next = self.huds.borrow_mut().update(
            self.mtm,
            &scene,
            |session| self.permissions.borrow().waiting_in(session),
            move |click| {
                if let Some(app) = weak.upgrade() {
                    let clicked = app.huds.borrow().clicked(click);
                    clicked.into_iter().for_each(|it| app.hud_clicked(it));
                }
            },
            move || {
                if let Some(app) = badge.upgrade() {
                    app.hud_clicked(Clicked::Badge);
                }
            },
        );
        self.hud_timer
            .set(next.look_after.map(Duration::from_millis));
        if next.moved {
            self.place_bubbles();
        }
    }

    fn quota_coins(&self, settings: &Settings) -> Vec<extras::ring::Coin> {
        if !settings.flag("sessionHudShowQuota") {
            return Vec::new();
        }
        if let Some(sources) = crate::extras::quota_sources(settings.flag("quotaMergeSources")) {
            self.quota.replace(sources);
        }
        extras::ring::read(
            &self.quota.borrow(),
            Some(settings.get("quotaRingHiddenProviders")),
            Some(settings.get("quotaRingShownProviders")),
            crate::extras::now_ms(),
        )
    }

    fn hud_clicked(&self, clicked: Clicked) {
        match clicked {
            Clicked::Session(id) => {
                self.huds.borrow_mut().read(&id);
                self.focus_session(&id);
            }
            Clicked::Badge | Clicked::Others => return self.open_dashboard(),
            Clicked::Pin => {
                let (_, pinned) = self.settings.borrow().hud();
                report(self.settings.borrow_mut().set_hud_pinned(!pinned));
                // Unpinned, it stays until the cursor leaves.
                self.huds.borrow_mut().open(self.now());
            }
        }
        self.update_hud();
    }

    /// Where the settings say, unless the pet is hidden.
    fn place_bubbles(&self) {
        if self.permissions.borrow().is_empty() || self.pet.is_hidden() {
            self.sync_permission_hotkeys();
            return;
        }
        let Some(pet_work) = self.pet.work_area() else {
            return;
        };
        let main_work = platform::native::work_areas(self.mtm)
            .first()
            .copied()
            .unwrap_or(pet_work);
        let (follow, preference, corner) = self.settings.borrow().bubble_placement();
        let placement = Placement {
            follow,
            preference,
            corner,
            body: self.pet.body_on_screen(),
            pet_work,
            main_work,
            on_top: self.on_top.get(),
            portuguese: self.portuguese(),
            avoid: self.huds.borrow().covers().to_vec(),
        };
        self.permissions.borrow_mut().place(self.mtm, &placement);
        self.sync_permission_hotkeys();
    }

    /// Gives the window the size chosen for the display it is on. Returns whether it changed.
    fn fit_side(&self) -> bool {
        let Some(work) = self.pet.work_area() else {
            return false;
        };
        let side = self.sizing.get().side(work);
        let changed = side != self.pet.side();
        if changed {
            self.pet.set_side(side);
            self.pet.save_place();
        }
        // The pet was dropped or its display changed: the HUD and the bubbles follow.
        self.update_hud();
        self.place_bubbles();
        changed
    }

    /// The colour chosen for the theme shown, if it allows colours.
    fn apply_tint(&self) {
        let skin = self.pet.skin();
        let theme = &skin.theme;
        let tint = self.settings.borrow().tint(&theme.id);
        let built_in = skin.folder.is_none();
        self.pet
            .set_tint(&tint.steps(&theme.id, theme.tints, built_in));
        self.dress_companions();
    }

    /// Puts on the pet what was chosen for the theme shown, or the hat of the holiday.
    fn apply_worn(&self) {
        const HOUR: Duration = Duration::from_secs(3600);
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.unwrap_or_default().as_millis() as i64;
        let local = now + i64::from(offset_minutes(now)) * 60_000;
        let day = 24 * 3600 * 1000;
        let (_, month, date) = extras::recap_time::civil_from_days(local.div_euclid(day));
        let skin = self.pet.skin();
        let (worn, holidays) = {
            let settings = self.settings.borrow();
            let id = &skin.theme.id;
            let holidays = settings.wears_for_holidays(id) && skin.theme.accessories.is_some();
            (settings.worn_on(id, (month, date)), holidays)
        };
        self.pet.set_worn(worn);
        let surprises = skin.theme.surprises(worn);
        self.reactions.borrow_mut().set_surprises(surprises);
        // The clock may be changed, so not only at midnight.
        let midnight = Duration::from_millis((day - local.rem_euclid(day)) as u64 + 1_000);
        self.holiday_timer.set(holidays.then(|| midnight.min(HOUR)));
    }

    fn apply_on_top(&self, on_top: bool, hides: bool) {
        self.on_top.set(on_top);
        self.pet.set_on_top(on_top);
        self.huds.borrow().set_on_top(on_top);
        self.sync_companions();
        let change = self.update_fullscreen(|hide, probe| hide.set_options(hides, on_top, probe));
        self.fullscreen_changed(change);
    }

    /// Something went fullscreen or left it, or the pet is on another display.
    fn look_for_fullscreen(&self) {
        let change = self.update_fullscreen(|hide, probe| hide.space_changed(probe));
        self.fullscreen_changed(change);
    }

    fn update_fullscreen(
        &self,
        change: impl FnOnce(&mut FullscreenHide, &dyn Fn() -> bool) -> Option<bool>,
    ) -> Option<bool> {
        let mut hide = self.fullscreen.get();
        // Only on the pet's own display: a video on another one is no reason to hide.
        let probe = || fullscreen_on(rect(self.pet.window()));
        let changed = change(&mut hide, &probe);
        self.fullscreen.set(hide);
        changed
    }

    /// Hides the pet while a fullscreen app is on its display, and shows it after.
    fn fullscreen_changed(&self, hidden: Option<bool>) {
        if hidden.is_some() {
            self.shown_over_fullscreen.set(false);
            self.apply_visibility();
        }
    }

    /// Hidden by the owner, by meeting mode or by a fullscreen app.
    fn apply_visibility(&self) {
        let by_fullscreen = self.fullscreen.get().is_hidden() && !self.shown_over_fullscreen.get();
        let hidden = self.owner_hid_pet.get() || by_fullscreen;
        if hidden == self.pet.is_hidden() {
            return;
        }
        let now = self.now();
        if hidden {
            // A walk ends where it is; it starts again once the pet is back.
            self.end_walk(Hold::Blocked, now);
            self.pet.set_hidden(true);
            self.pet.save_place();
            self.permissions.borrow_mut().set_hidden(true);
            self.sync_permission_hotkeys();
        } else {
            self.pet.set_hidden(false);
            // Gravity: whatever stopped in the air drops.
            self.start_fall(None);
            self.place_bubbles();
        }
        self.refresh(None, now);
    }

    /// To the middle of this display, at the size chosen for it; with gravity, it then falls.
    /// The display it is already on stays as it is, but the primary one is always a way back.
    fn send_to_display(&self, at: usize) {
        if self.mini.borrow().is_on() {
            return;
        }
        let screens = self.screens();
        let Some(screen) = screens.get(at) else {
            return;
        };
        let bounds: Vec<Rect> = screens.iter().map(|screen| rect(screen.bounds)).collect();
        let here = platform::nearest_display(rect(self.pet.window()), &bounds);
        let on_screen = self.pet.on_screen_place(self.pet.window_at()) == self.pet.window_at();
        if at != 0 && here == Some(at) && on_screen {
            return;
        }
        let work = rect(screen.work);
        self.pet.set_side(self.sizing.get().side(work));
        self.pet.place_at(platform::centered(work, self.pet.side()));
        self.pet.save_place();
        self.start_fall(None);
        self.look_for_fullscreen();
        self.refresh(None, self.now());
    }

    /// From the menu: `change` gets the size and the work area the pet is on.
    fn change_size(&self, change: impl FnOnce(&mut Sizing, Rect)) {
        let Some(work) = self.pet.work_area() else {
            return;
        };
        let mut sizing = self.sizing.get();
        change(&mut sizing, work);
        self.sizing.set(sizing);
        report(self.settings.borrow_mut().set_sizing(&sizing));
        let changed = self.fit_side();
        if changed && self.mini.borrow().is_on() {
            // Back to the edge, at the new size.
            self.displays_changed();
        } else if changed {
            // A fall ends when the size changes, and the feet may be higher.
            self.start_fall(None);
        }
        self.refresh(None, self.now());
    }

    fn set_gravity(&self, on: bool) {
        report(self.settings.borrow_mut().set_gravity(on));
        self.gravity.set(on);
        if on {
            // A pet left in the air drops at once.
            self.start_fall(None);
        } else if self.pet.is_falling() {
            // It stays where it is, but not between two displays.
            self.pet.stop_moving();
            self.pet.keep_on_screen();
        }
        self.refresh(None, self.now());
    }

    /// For the next throw; one in the air ends as it began.
    fn set_throws_across(&self, on: bool) -> io::Result<()> {
        self.settings.borrow_mut().set_throws_across(on)
    }

    /// Whether this throw goes on into other displays.
    fn crosses(&self, throw: Option<[f64; 2]>) -> bool {
        throw.is_some() && self.gravity.get() && self.settings.borrow().throws_across()
    }

    /// It crosses, and a display touches the side it is thrown at.
    fn leaves_display(&self, throw: Option<[f64; 2]>) -> bool {
        let (Some([vx, _]), Some(here)) = (throw, self.pet_screen()) else {
            return false;
        };
        let [x, _, w, _] = here.bounds;
        self.crosses(throw)
            && self.screens().iter().any(|screen| {
                let [sx, _, sw, _] = screen.bounds;
                let gap = if vx > 0.0 { sx - (x + w) } else { sx + sw - x };
                gap.abs() <= 1.0
            })
    }

    /// With gravity on, drops the pet to the floor below it, or throws it with this speed.
    /// Returns whether it left the ground.
    fn start_fall(&self, throw: Option<[f64; 2]>) -> bool {
        if !self.gravity.get() || self.mini.borrow().is_on() {
            return false;
        }
        let Some((floor, walls)) = self.pet.fall_room() else {
            return false;
        };
        if reduce_motion() {
            // No flight: straight onto the floor, as a walk goes straight to its end.
            let [x, y] = self.pet.window_at();
            if floor - y >= 2.0 {
                self.pet.place_at([x, floor]);
                self.pet.save_place();
            }
            return false;
        }
        let turns = !self.asleep.get();
        let weak = self.this.clone();
        let across = (self.crosses(throw)).then(|| self.pet.throw_rooms());
        self.pet.fall(
            |at, now| match (throw, across) {
                (Some(speed), Some((rooms, body))) => {
                    Fall::throw_across(at, speed, rooms, body, now)
                }
                (Some(speed), None) => Fall::throw(at, speed, floor, Some(walls), now),
                (None, _) => Fall::drop(at, floor, now),
            },
            turns,
            move |landed| {
                if let Some(app) = weak.upgrade() {
                    app.fall_ended(landed);
                }
            },
        )
    }

    /// `landed` has the strength of the landing; `None` when something stopped the fall.
    fn fall_ended(&self, landed: Option<f64>) {
        let now = self.now();
        if self.drag_pose_held.take() {
            self.reactions.borrow_mut().drag_end(now);
        }
        if let Some(intensity) = landed {
            // It may have landed on a display of another size.
            // Then it has the size for it, and the feet may be higher.
            if self.fit_side() && self.start_fall(None) {
                return self.refresh(None, now);
            }
            self.look_for_fullscreen();
            if !self.asleep.get() {
                self.pet.squash(intensity);
            }
            self.pet.save_place();
        }
        self.refresh(None, now);
    }

    /// Before something else moves the pet.
    fn end_walk(&self, hold: Hold, now: u64) {
        if self.roam.borrow_mut().allow(hold, now) {
            self.pet.stop_moving();
            self.walk_stopped(now);
            self.pet.save_place();
        }
    }

    fn walk_stopped(&self, now: u64) {
        self.pet.set_walk(None);
        self.reactions.borrow_mut().hold(false, now);
    }

    /// Opens the picker over the pet's display.
    fn choose_area(&self) {
        let Some(screen) = self.pet_screen() else {
            return;
        };
        let [wx, wy, ww, wh] = screen.work;
        let initial = match self.fence.borrow().status() {
            FenceStatus::On(Area {
                left,
                top,
                right,
                bottom,
            }) => {
                let x = (ww * left).round();
                let y = (wh * top).round();
                Some([x, y, (ww * right).round() - x, (wh * bottom).round() - y])
            }
            _ => None,
        };
        let pet = window_size(self.pet.window());
        let weak = self.this.clone();
        let picker = AreaPicker::open(
            self.mtm,
            Rect {
                x: wx,
                y: wy,
                w: ww,
                h: wh,
            },
            initial,
            pet,
            picker_text(self.portuguese()),
            move |selection| {
                let Some(app) = weak.upgrade() else { return };
                let area = selection.and_then(|s| selection_to_area(s, [ww, wh], pet));
                if let Some(area) = area {
                    report(app.area_file.save(area));
                    app.read_area();
                }
                app.picker.take();
            },
        );
        self.picker.replace(Some(picker));
    }

    /// The theme has mini mode, and the owner did not turn it off.
    fn mini_allowed(&self) -> Option<MiniRules> {
        let off = self.settings.borrow().flag("disableMiniMode");
        self.mini_rules.get().filter(|_| !off)
    }

    fn walk_into_mini(&self) {
        let Some(rules) = self.mini_allowed() else {
            return;
        };
        if self.mini.borrow().is_on() {
            return;
        }
        self.end_walk(Hold::Blocked, self.now());
        self.pet.stop_moving();
        let walk = {
            let mut mini = self.mini.borrow_mut();
            mini.set_rules(rules);
            mini.walk_from(self.pet.window(), &self.screens())
        };
        self.pet.set_mini(Some(self.mini.borrow().edge()));
        self.update(|machine, _| Some(machine.shown()));
        let weak = self.this.clone();
        self.pet.go(
            |from, now| Path::walk(from, walk.walk_to, now, 120.0, 0.0),
            move || {
                let Some(app) = weak.upgrade() else { return };
                let weak = app.this.clone();
                app.pet.go(
                    |from, now| Path::jump(from, walk.jump_to, now),
                    move || {
                        if let Some(app) = weak.upgrade() {
                            app.landed_in_mini(walk.rest);
                        }
                    },
                );
            },
        );
    }

    /// After a drag, if the pet was dropped at the side of a display.
    fn drop_into_mini(&self) {
        let Some(rules) = self.mini_allowed() else {
            return;
        };
        let entry = {
            let mut mini = self.mini.borrow_mut();
            mini.set_rules(rules);
            mini.drop_at(self.pet.window(), &self.screens())
        };
        let Some(entry) = entry else { return };
        self.pet.set_mini(Some(self.mini.borrow().edge()));
        self.update_seam();
        let weak = self.this.clone();
        self.pet.go(
            |from, now| Path::slide(from, entry.rest, now, entry.slide_ms),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.landed_in_mini(entry.rest);
                }
            },
        );
    }

    fn landed_in_mini(&self, rest: [f64; 2]) {
        self.pet.place_at(rest);
        let now = self.now();
        self.mini.borrow_mut().arrived(now);
        self.follow_cursor();
        self.update_seam();
        self.save_mini();
        self.update(|machine, _| Some(machine.shown()));
    }

    fn leave_mini(&self) {
        let to = {
            let mut mini = self.mini.borrow_mut();
            if !mini.is_on() || mini.is_leaving() {
                return;
            }
            self.pet.stop_moving();
            mini.leave(&self.screens(), |at| self.pet.on_screen_place(at))
        };
        self.update(|machine, _| Some(machine.shown()));
        let weak = self.this.clone();
        self.pet.go(
            |from, now| Path::jump(from, to, now),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.left_mini();
                }
            },
        );
    }

    fn left_mini(&self) {
        self.mini.borrow_mut().left();
        self.follow_cursor();
        self.pet.set_mini(None);
        self.pet.set_seam(None);
        self.pet.keep_on_screen();
        self.fit_side();
        self.pet.save_place();
        self.save_mini();
        // It jumped out at the height it was, which may be in the air.
        self.start_fall(None);
        self.update(|machine, _| Some(machine.shown()));
    }

    fn peek(&self, peek: PeekMove) {
        self.pet
            .go(|from, now| Path::slide(from, peek.to, now, peek.ms), || {});
    }

    /// The pet's movement was stopped first.
    fn displays_changed(&self) {
        // The picker covered a display that may be gone.
        if let Some(picker) = self.picker.take() {
            picker.cancel();
        }
        let (on, leaving) = {
            let mini = self.mini.borrow();
            (mini.is_on(), mini.is_leaving())
        };
        if !on {
            self.pet.keep_on_screen();
            self.fit_side();
            // A fall the change stopped, or a pet the change moved, drops to the new floor.
            self.start_fall(None);
            self.look_for_fullscreen();
        } else if leaving {
            self.left_mini();
        } else {
            self.fit_side();
            let size = window_size(self.pet.window());
            let at = self
                .mini
                .borrow_mut()
                .display_changed(size, &self.screens());
            self.pet.place_at(at);
            self.pet.set_mini(Some(self.mini.borrow().edge()));
            self.update_seam();
            self.save_mini();
            self.update(|machine, _| Some(machine.shown()));
        }
    }

    /// A theme without mini mode puts the pet back at once.
    fn theme_changed_mini(&self) {
        let rules = self.read_mini_rules();
        self.mini_rules.set(rules);
        if !self.mini.borrow().is_on() {
            return;
        }
        match rules {
            None => {
                let to = self
                    .mini
                    .borrow_mut()
                    .leave(&self.screens(), |at| self.pet.on_screen_place(at));
                self.pet.place_at(to);
                self.left_mini();
            }
            Some(rules) => {
                self.mini.borrow_mut().set_rules(rules);
                self.displays_changed();
            }
        }
    }

    fn update_seam(&self) {
        let seam = {
            let mini = self.mini.borrow();
            mini.seam().map(|seam| (seam, mini.edge()))
        };
        self.pet.set_seam(seam);
    }

    fn save_mini(&self) {
        let saved = self.mini.borrow().saved();
        report(self.settings.borrow_mut().set_mini(saved));
    }

    fn remote(&self) -> Remote {
        Arc::new(MainThreadBound::new(self.this.clone(), self.mtm))
    }
}

/// In the language of the system, English or Brazilian Portuguese.
fn picker_text(portuguese: bool) -> PickerText {
    let [hint, too_small, cancel, apply] = if portuguese {
        [
            "Arraste para desenhar a área por onde o pet pode passear.",
            "A área precisa ser pelo menos do tamanho do pet.",
            "Cancelar",
            "Usar esta área",
        ]
    } else {
        [
            "Drag to draw the area where the pet may roam.",
            "The area must be at least as large as the pet.",
            "Cancel",
            "Use This Area",
        ]
    };
    PickerText {
        hint: hint.into(),
        too_small: too_small.into(),
        cancel: cancel.into(),
        apply: apply.into(),
    }
}

fn shortcut_number(action: Shortcut) -> u32 {
    let at = Shortcut::ALL.iter().position(|a| *a == action);
    u32::try_from(at.unwrap_or_default()).unwrap_or_default()
}

/// Milliseconds since 1970, which go on while the Mac sleeps.
fn wall_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// Hours and minutes of a wall time, as the clock here shows them.
fn clock_time(at_ms: u64) -> String {
    let at_ms = i64::try_from(at_ms).unwrap_or_default();
    let minutes = at_ms.div_euclid(60_000) + i64::from(offset_minutes(at_ms));
    let minutes = minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The original's warning before permission automation is turned on.
fn automation_warning(mode: Mode, portuguese: bool) -> Confirm {
    let unattended = mode == Mode::Unattended;
    let t = |en: &str, pt: &str| if portuguese { pt } else { en }.to_owned();
    let title = match unattended {
        false => t(
            "Auto-approve tool requests?",
            "Aprovar pedidos de ferramenta automaticamente?",
        ),
        true => t(
            "Automate tools and decisions?",
            "Automatizar ferramentas e decisões?",
        ),
    };
    let text = match unattended {
        false => t(
            "When enabled, supported tool requests such as terminal commands, file writes, and \
             deletions are approved without asking each time. Questions and plan reviews still \
             wait for you.",
            "Quando ativado, pedidos de ferramenta suportados — como comandos de terminal, \
             escrita e exclusão de arquivos — são aprovados sem perguntar toda vez. Perguntas e \
             revisões de plano continuam esperando por você.",
        ),
        true => t(
            "When enabled, supported requests are handled automatically: tools are approved, \
             questions are answered, and plans are approved. Use this only if you are \
             comfortable letting the agent decide for you. After Clawd restarts, this resets to \
             Question prompts only.",
            "Quando ativado, os pedidos suportados são tratados automaticamente: ferramentas \
             são aprovadas, perguntas são respondidas e planos são aprovados. Use isso só se \
             você estiver à vontade para deixar o agente decidir por você. Depois que o Clawd \
             reiniciar, esta opção volta para Somente perguntas.",
        ),
    };
    let confirm = match unattended {
        false => t("Auto-approve tools", "Aprovar ferramentas automaticamente"),
        true => t("Handle all automatically", "Tratar tudo automaticamente"),
    };
    Confirm {
        title,
        text,
        checkbox: t(
            "I understand the risks. Don’t remind me when enabling this again.",
            "Entendo os riscos. Não avisar novamente ao ativar esta opção.",
        ),
        confirm,
        cancel: t("Cancel", "Cancelar"),
    }
}

fn rect([x, y, w, h]: [f64; 4]) -> Rect {
    Rect { x, y, w, h }
}

fn area(Rect { x, y, w, h }: Rect) -> [f64; 4] {
    [x, y, w, h]
}

fn window_size([_, _, w, h]: [f64; 4]) -> [f64; 2] {
    [w, h]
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
        tmux,
        quota,
        computer,
        metadata_only,
        tests_passed,
        turn_ask,
        asks_for,
    }: Report,
    remote: Remote,
) {
    tools::note_arrival(&event.agent);
    if !tools::is_followed(&event.agent) {
        return;
    }
    if (quota.as_ref())
        .is_some_and(|quota| crate::extras::line_quota(&event.agent, quota, computer.as_deref()))
    {
        with_app(remote.clone(), App::update_hud);
    }
    if metadata_only {
        if event.context.is_some() || event.model.is_some() {
            with_app(remote, move |app| {
                app.update(|machine, _| {
                    machine.on_status_line(&event.session, event.context, event.model);
                    None
                });
            });
        }
        return;
    }
    crate::extras::record(&event);
    if let Some(pid) = hook_pid {
        let mut owner = match agents::registry::find(&event.agent) {
            Some(agent) if agent.id != "claude-code" => {
                find_owner_of(pid, &agent.process_names, read_process)
            }
            _ => find_owner(pid, read_process),
        };
        if let Some(Tmux {
            socket,
            server: Some(server),
            pane: Some(pane),
        }) = &tmux
            && !owner.terminal
            && owner.chain.contains(server)
            && let Some(program) = tmux_program(std::env::home_dir().as_deref())
        {
            let clients = tmux_clients(&program, socket.as_deref(), pane);
            event.tmux_client = owner.through_tmux(*server, &clients, read_process);
        }
        if matches!(event.pane, Some(Pane::Herdr { .. })) && !owner.terminal {
            owner.through_herdr(&all_processes());
        }
        event.agent_pid = owner.agent;
        event.source_pid = owner.source;
        event.headless |= owner.headless;
        event.pid_chain = owner.chain;
        event.tmux_socket = tmux.and_then(|tmux| tmux.socket);
    }
    event.muted = !tools::alerts(&event.agent);
    tools::heard(&event);
    with_app(remote, move |app| {
        if let Some(passed) = tests_passed {
            app.tests_ended(passed, event.headless);
        }
        // The questions of a session that ended have nobody to answer to.
        if event.agent == "codex" && event.name == "SessionEnd" {
            app.told_enough(&event.session, None);
        }
        let about = event.clone();
        app.update(|machine, now| machine.on_event(event, now));
        app.claude_went_on(&about, turn_ask);
        app.kimi_went_on(&about, asks_for);
        app.kiro_went_on(&about);
    });
}

/// How the theme is to be shown, from what was chosen for it.
fn look_for(settings: &Settings, id: &str) -> Look {
    Look {
        variant: settings.variant(id).map(str::to_owned),
        dark: settings.appearance(id).is_dark(system_is_dark()),
        overrides: settings.overrides(id).cloned(),
        resting: settings.resting(id).map(str::to_owned),
    }
}
