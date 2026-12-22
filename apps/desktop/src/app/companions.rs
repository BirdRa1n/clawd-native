//! The extra pets: a window for each one that shows, moved by the tools given to it, and their
//! page in the Settings window. The catalog and its rules are in `extras::companions`.

use super::settings_window::{Target, say};
use super::{App, look_for, report, with_app};
use crate::pet::Pet;
use crate::sounds::Cue;
use crate::themes::Skin;
use crate::tools;
use agents::install::Status;
use clawd_core::{Shown, State};
use extras::companions::{Catalog, Facts, Op, Recent, Session, assignments, displayed_on, project};
use platform::native::{Change, Input, Page, PageRow, PageSection, Timer};
use platform::{MenuItem, pet_side};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use ui::{Lang, Scale};

/// More would not fit in the menu of a tool, nor in the memory the app promises.
const MOST: usize = 6;

struct Extra {
    pet: Rc<Pet>,
    /// As the catalog names them.
    theme: String,
    size: String,
}

/// What the pets were last drawn for: nothing is done again while it is the same.
#[derive(Clone, PartialEq)]
struct Seen {
    version: u64,
    waiting: Vec<String>,
    asleep: bool,
    main_sleeps: bool,
    hidden: bool,
    on_top: bool,
}

pub(super) struct Companions {
    catalog: RefCell<Catalog>,
    /// Where each pet's place is remembered.
    folder: PathBuf,
    shown: RefCell<HashMap<String, Extra>>,
    seen: RefCell<Option<Seen>>,
    timer: Timer,
    /// Pets are being made, which may refresh the app.
    busy: Cell<bool>,
}

impl Companions {
    pub fn new(own: &Path, timer: Timer) -> Self {
        Self {
            catalog: RefCell::new(Catalog::open(own)),
            folder: own.to_owned(),
            shown: RefCell::default(),
            seen: RefCell::default(),
            timer,
            busy: Cell::new(false),
        }
    }

    fn place_file(&self, id: &str) -> PathBuf {
        self.folder.join(format!("companion-{id}.json"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PetRow {
    Enable,
    Create,
    Name(String),
    Visible(String),
    Theme(String, Vec<String>),
    Size(String),
    Delete(String),
    /// An agent, and the pets of its menu after the main one.
    Tool(String, Vec<String>),
}

/// The visible pets of the catalog: id, theme and size.
fn visible(catalog: &Value) -> Vec<(String, String, String)> {
    if catalog["enabled"] != true {
        return Vec::new();
    }
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    (catalog["pets"].as_array().into_iter().flatten())
        .filter(|pet| pet["visible"] == true)
        .map(|pet| (text(&pet["id"]), text(&pet["theme"]), text(&pet["size"])))
        .collect()
}

fn state_of(name: &str) -> State {
    match name {
        "notification" => State::Notification,
        "happy" => State::Attention,
        "juggling" => State::Juggling,
        "executing" => State::Executing,
        "working" => State::Working,
        "thinking" => State::Thinking,
        "sleeping" => State::Sleeping,
        _ => State::Idle,
    }
}

fn share(size: &str) -> f64 {
    let number = size.strip_prefix("P:").and_then(|n| n.parse().ok());
    // The original's sizes by letter.
    number.unwrap_or(match size {
        "S" => 9.0,
        "L" => 15.0,
        _ => 12.0,
    })
}

fn facts(views: &[clawd_core::SessionView]) -> Vec<Session> {
    (views.iter())
        .map(|view| {
            let event = Some(view.event.clone()).filter(|event| !event.is_empty());
            let is_notice = event.as_deref() == Some("Notification");
            Session {
                agent: view.agent.clone(),
                state: if view.helpers > 0 {
                    State::Juggling.name().into()
                } else {
                    view.state.name().into()
                },
                headless: view.headless,
                recent: vec![Recent {
                    event,
                    state: is_notice.then(|| "notification".into()),
                    at: Some(view.event_at as f64),
                }],
                awaiting_input_since_stop: false,
                last_stop_at: None,
            }
        })
        .collect()
}

impl App {
    /// The catalog changed, or the app starts: windows open and close, and the main pet leaves
    /// the tools that others show.
    pub(super) fn companions_changed(&self) {
        if self.companions.busy.replace(true) {
            return;
        }
        let catalog = self.companions.catalog.borrow().snapshot().clone();
        let wanted = visible(&catalog);
        {
            let mut shown = self.companions.shown.borrow_mut();
            shown.retain(|id, extra| {
                let stays = wanted.iter().any(|(other, ..)| other == id);
                if !stays {
                    extra.pet.set_hidden(true);
                }
                stays
            });
        }
        for (at, (id, theme, size)) in wanted.iter().enumerate() {
            self.fit_companion(at, id, theme, size);
        }
        self.companions.seen.take();
        self.companions.busy.set(false);
        let mut elsewhere: Vec<String> = assignments(&catalog)
            .into_iter()
            .map(|(agent, _)| agent)
            .filter(|agent| displayed_on(&catalog, agent).is_some())
            .collect();
        elsewhere.sort_unstable();
        self.update(|machine, now| machine.set_elsewhere(elsewhere, now));
    }

    /// Opens a pet, or gives it its theme and size.
    fn fit_companion(&self, at: usize, id: &str, theme: &str, size: &str) {
        let (known, same_theme, same_size) = match self.companions.shown.borrow().get(id) {
            Some(extra) => (true, extra.theme == theme, extra.size == size),
            None => (false, false, false),
        };
        if !known {
            let file = self.companions.place_file(id);
            let is_new = !file.exists();
            let look = look_for(&self.settings.borrow(), theme);
            let skin = self.themes.ready(theme, &look);
            let made = Pet::new(
                self.mtm,
                file,
                skin.unwrap_or_else(Skin::fallback),
                State::Idle.into(),
                self.settings.borrow().flag("allowEdgePinning"),
                |work| pet_side(share(size), work),
            );
            let pet = match made {
                Ok(pet) => pet,
                Err(error) => return report(Err(error)),
            };
            if is_new {
                // Beside the main pet, on the side with room, and not over the others.
                let [x, y, w, h] = self.pet.window();
                let side = pet.side();
                let step = (at + 1) as f64 * side;
                let right = [x + w - side + step, y + h - side];
                let fits = pet.on_screen_place(right) == right;
                pet.place_at(if fits {
                    right
                } else {
                    [x - step, y + h - side]
                });
                pet.keep_on_screen();
                pet.save_place();
            }
            self.companion_menu(id, &pet);
            pet.set_on_top(self.on_top.get());
            let extra = Extra {
                pet,
                theme: theme.into(),
                size: size.into(),
            };
            self.companions.shown.borrow_mut().insert(id.into(), extra);
        } else if !same_size {
            let pet = self.companion(id);
            if let Some((pet, work)) = pet.and_then(|pet| Some((pet.clone(), pet.work_area()?))) {
                pet.set_side(pet_side(share(size), work));
                pet.save_place();
            }
        }
        if let Some(extra) = self.companions.shown.borrow_mut().get_mut(id) {
            extra.theme = theme.into();
            extra.size = size.into();
        }
        if !same_theme {
            self.dress_companion(id.into(), theme.into());
        }
    }

    /// As `Pet::set_pins`, for all of them.
    pub(super) fn pin_companions(&self, pins: bool) {
        for extra in self.companions.shown.borrow().values() {
            extra.pet.set_pins(pins);
        }
    }

    pub(super) fn companions_follow_motion(&self) {
        for extra in self.companions.shown.borrow().values() {
            extra.pet.follow_motion();
        }
    }

    fn companion(&self, id: &str) -> Option<Rc<Pet>> {
        (self.companions.shown.borrow().get(id)).map(|extra| extra.pet.clone())
    }

    /// Again as the settings say: the colours or the drawings of a theme changed.
    pub(super) fn dress_companions(&self) {
        let shown = self.companions.shown.borrow();
        let all: Vec<_> = (shown.iter())
            .map(|(id, extra)| (id.clone(), extra.theme.clone()))
            .collect();
        drop(shown);
        for (id, theme) in all {
            self.dress_companion(id, theme);
        }
    }

    /// Its theme, converted on another thread when it was not yet. One that cannot be opened
    /// leaves the pet as it is.
    fn dress_companion(&self, id: String, theme: String) {
        let look = look_for(&self.settings.borrow(), &theme);
        if let Some(skin) = self.themes.ready(&theme, &look) {
            return self.companion_dressed(&id, &theme, skin);
        }
        let (themes, remote) = (self.themes.clone(), self.remote());
        std::thread::spawn(move || {
            let result = themes.prepare(&theme, &look);
            with_app(remote, move |app| match result {
                Ok(skin) => app.companion_dressed(&id, &theme, skin),
                Err(error) => eprintln!("extra pet: {theme}: {error}"),
            });
        });
    }

    fn companion_dressed(&self, id: &str, theme: &str, skin: Skin) {
        let shown = self.companions.shown.borrow();
        // Another theme may have been picked meanwhile.
        if let Some(extra) = shown.get(id).filter(|extra| extra.theme == theme) {
            let tint = self.settings.borrow().tint(&skin.theme.id);
            let built_in = skin.folder.is_none();
            let steps = tint.steps(&skin.theme.id, skin.theme.tints, built_in);
            report(extra.pet.set_skin(skin));
            extra.pet.set_tint(&steps);
        }
    }

    fn companion_menu(&self, id: &str, pet: &Pet) {
        let (weak, of) = (self.this.clone(), id.to_owned());
        let items = move || {
            let Some(app) = weak.upgrade() else {
                return Vec::new();
            };
            let lang = app.lang();
            let action = |key| MenuItem::from(say(lang, key).as_str());
            vec![
                MenuItem::Label {
                    title: app.companion_name(&of),
                },
                MenuItem::Separator,
                action("companionManageInSettings"),
                action("companionHide"),
            ]
        };
        let (weak, of) = (self.this.clone(), id.to_owned());
        pet.set_menu(items, move |index| {
            let Some(app) = weak.upgrade() else { return };
            match index {
                0 => app.open_settings_at(Some("companions")),
                _ => {
                    // Not now: it is this pet's own menu that is closing.
                    let of = of.clone();
                    with_app(app.remote(), move |app| {
                        app.change_companions(Op::Visibility(of, false));
                        app.refresh_settings();
                    });
                }
            }
        });
    }

    fn companion_name(&self, id: &str) -> String {
        let catalog = self.companions.catalog.borrow();
        let pets = catalog.snapshot()["pets"].as_array();
        let pet = pets.into_iter().flatten().find(|pet| pet["id"] == id);
        pet.map_or(String::new(), |pet| {
            pet["name"].as_str().unwrap_or_default().into()
        })
    }

    pub(super) fn companions_due(&self) {
        self.companions.seen.take();
        self.sync_companions();
    }

    /// Each extra pet shows what its tools do. Costs nothing without extra pets, and next to
    /// nothing while nothing changed.
    pub(super) fn sync_companions(&self) {
        if self.companions.busy.get() || self.companions.shown.borrow().is_empty() {
            return;
        }
        let now = self.now();
        let seen = Seen {
            version: self.machine.borrow().version(),
            waiting: self.permissions.borrow().agents(),
            asleep: self.asleep.get(),
            main_sleeps: matches!(self.pet.shown().state, State::Sleeping | State::Collapsing),
            hidden: self.pet.is_hidden(),
            on_top: self.on_top.get(),
        };
        let before = self.companions.seen.replace(Some(seen.clone()));
        if before.as_ref() == Some(&seen) {
            return;
        }
        let sessions = facts(&self.machine.borrow().snapshot().sessions);
        let enabled = |agent: &str| tools::alerts(agent);
        let facts = Facts {
            sessions: &sessions,
            waiting_permissions: &seen.waiting,
            quiet: seen.asleep,
            main_sleeping: seen.main_sleeps,
            notifications_enabled: &enabled,
        };
        let catalog = self.companions.catalog.borrow().snapshot().clone();
        let mut next: Option<u64> = None;
        let mut cue = None;
        for (id, extra) in self.companions.shown.borrow().iter() {
            let pet = &extra.pet;
            if before.as_ref().is_some_and(|it| it.on_top != seen.on_top) {
                pet.set_on_top(seen.on_top);
            }
            pet.set_hidden(seen.hidden);
            let (name, until) = project(id, &catalog, &facts, now as f64);
            let state = state_of(&name);
            if state != pet.shown().state {
                // The main pet is silent about a tool that it does not show.
                cue = cue.or_else(|| Cue::of(state));
                report(pet.show(Shown::from(state), None, None));
            }
            let rests = self.pet_rests(pet);
            let wakes = [
                until.map(|until| until as u64),
                rests.map(|left| now + left.as_millis() as u64 + 1),
            ];
            next = wakes.into_iter().flatten().chain(next).min();
        }
        if let Some(cue) = cue {
            self.play(cue, now);
        }
        let after = next.map(|at| Duration::from_millis(at.saturating_sub(now).max(1)));
        self.companions.timer.set(after);
    }

    /// Changes the catalog, and the pets with it.
    fn change_companions(&self, op: Op) {
        let deleted = match &op {
            Op::Delete(id) => Some(self.companions.place_file(id)),
            _ => None,
        };
        let changed = (self.companions.catalog.borrow_mut().update(op)).map(drop);
        if !self.explain_unsaved(changed.map_err(std::io::Error::other)) {
            return;
        }
        self.companions_changed();
        if let Some(file) = deleted {
            let _ = std::fs::remove_file(file);
        }
    }

    pub(super) fn companions_page(&self, lang: Lang) -> Page {
        let catalog = self.companions.catalog.borrow();
        let themes: Vec<(String, String)> = (self.themes.list().into_iter())
            .filter(|theme| theme.problem.is_none())
            .map(|theme| (theme.id, theme.name))
            .collect();
        let tools = if catalog.snapshot()["enabled"] == true {
            let given = assignments(catalog.snapshot());
            let mut tools: Vec<(String, String)> =
                vec![("claude-code".into(), "Claude Code".into())];
            for tool in tools::tools(&self.places.home, None) {
                if tool.status != Status::NoAgent || given.contains_key(tool.id) {
                    tools.push((tool.id.into(), tool.name.to_string()));
                }
            }
            tools
        } else {
            Vec::new()
        };
        let (sections, targets) =
            sections(lang, catalog.snapshot(), catalog.locked(), &themes, &tools);
        self.settings_rows.replace(targets);
        Page {
            title: say(lang, "companionsTitle"),
            subtitle: say(lang, "companionsDesc"),
            sections,
            ..Page::default()
        }
    }

    pub(super) fn pet_row_changed(&self, row: PetRow, change: Change) {
        let op = match (row, change) {
            (PetRow::Enable, Change::Flag(on)) => Op::Enable(on),
            (PetRow::Create, Change::Press) => {
                let count = {
                    let catalog = self.companions.catalog.borrow();
                    catalog.snapshot()["pets"].as_array().map_or(0, Vec::len)
                };
                let name = format!("{} {}", say(self.lang(), "ownPetsNew"), count + 2);
                // The original starts with a theme that is not in this app, so the pet appears
                // only once it has one of ours.
                let created = (self
                    .companions
                    .catalog
                    .borrow_mut()
                    .update(Op::Create(name)))
                .map(drop);
                if !self.explain_unsaved(created.map_err(std::io::Error::other)) {
                    return;
                }
                let made = {
                    let catalog = self.companions.catalog.borrow();
                    let pets = catalog.snapshot()["pets"].as_array().cloned();
                    pets.filter(|pets| pets.len() > count)
                        .and_then(|pets| Some(pets.last()?["id"].as_str()?.to_owned()))
                };
                match made {
                    Some(id) => Op::Theme(id, self.pet.theme()),
                    None => return,
                }
            }
            (PetRow::Name(id), Change::Text(name)) if !name.trim().is_empty() => {
                Op::Rename(id, name)
            }
            (PetRow::Visible(id), Change::Flag(on)) => Op::Visibility(id, on),
            (PetRow::Theme(id, themes), Change::Pick(at)) => match themes.get(at) {
                Some(theme) => Op::Theme(id, theme.clone()),
                None => return,
            },
            (PetRow::Size(id), Change::Amount(amount)) => {
                let size = Scale::SizeShare.saved(amount);
                Op::Size(id, size.as_str().unwrap_or_default().into())
            }
            (PetRow::Tool(agent, pets), Change::Pick(at)) => Op::Assign {
                agent,
                pet: at.checked_sub(1).and_then(|at| pets.get(at).cloned()),
            },
            (PetRow::Delete(id), Change::Press) => {
                return self.ask_first(
                    "companionDelete",
                    "ownPetsDeleteAsk",
                    "companionDelete",
                    move |app| app.change_companions(Op::Delete(id)),
                );
            }
            _ => return,
        };
        self.change_companions(op);
    }
}

fn sections(
    lang: Lang,
    catalog: &Value,
    locked: bool,
    themes: &[(String, String)],
    tools: &[(String, String)],
) -> (Vec<PageSection>, Vec<Target>) {
    let mut targets = Vec::new();
    let mut row = |target: PetRow, label: String, description: String, input| {
        targets.push(Target::Pet(target));
        PageRow {
            id: targets.len() - 1,
            label,
            description,
            input,
            enabled: !locked,
        }
    };
    let on = catalog["enabled"] == true;
    let why = if locked {
        "ownPetsBroken"
    } else {
        "ownPetsOnDesc"
    };
    let switch = row(
        PetRow::Enable,
        say(lang, "ownPetsOn"),
        say(lang, why),
        Input::Switch(on),
    );
    let mut out = vec![PageSection {
        title: String::new(),
        rows: vec![switch],
    }];
    if !on {
        return (out, targets);
    }
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let pets: Vec<&Value> = catalog["pets"].as_array().into_iter().flatten().collect();
    for pet in &pets {
        let id = text(&pet["id"]);
        let name = text(&pet["name"]);
        let mut ids: Vec<String> = themes.iter().map(|(id, _)| id.clone()).collect();
        let mut names: Vec<String> = themes.iter().map(|(_, name)| name.clone()).collect();
        let theme = text(&pet["theme"]);
        let picked = ids.iter().position(|id| *id == theme).unwrap_or_else(|| {
            // Gone from this Mac: shown by its id until another is picked.
            ids.push(theme.clone());
            names.push(theme.clone());
            ids.len() - 1
        });
        let mut line = |target, key, input| row(target, say(lang, key), String::new(), input);
        let rows = vec![
            line(
                PetRow::Name(id.clone()),
                "companionName",
                Input::Text {
                    value: name.clone(),
                    placeholder: String::new(),
                },
            ),
            line(
                PetRow::Visible(id.clone()),
                "companionVisible",
                Input::Switch(pet["visible"] == true),
            ),
            line(
                PetRow::Theme(id.clone(), ids),
                "ownPetsTheme",
                Input::Choice {
                    options: names,
                    picked,
                },
            ),
            line(
                PetRow::Size(id.clone()),
                "ownPetsSize",
                Input::Slider {
                    value: Scale::SizeShare.shown(&pet["size"]),
                    min: 1.0,
                    max: 100.0,
                    step: 1.0,
                    unit: String::new(),
                },
            ),
            line(
                PetRow::Delete(id),
                "companionDelete",
                Input::Button(say(lang, "companionDelete")),
            ),
        ];
        out.push(PageSection { title: name, rows });
    }
    if pets.len() < MOST {
        let button = Input::Button(say(lang, "companionCreate"));
        out.push(PageSection {
            title: String::new(),
            rows: vec![row(
                PetRow::Create,
                say(lang, "companionCreate"),
                String::new(),
                button,
            )],
        });
    }
    if !pets.is_empty() {
        let ids: Vec<String> = pets.iter().map(|pet| text(&pet["id"])).collect();
        let mut options = vec![say(lang, "companionPrimary")];
        options.extend(pets.iter().map(|pet| text(&pet["name"])));
        let rows = (tools.iter())
            .map(|(agent, name)| {
                let owner = catalog["assignments"][agent.as_str()].as_str();
                let picked = owner.and_then(|owner| ids.iter().position(|id| id == owner));
                row(
                    PetRow::Tool(agent.clone(), ids.clone()),
                    name.clone(),
                    String::new(),
                    Input::Choice {
                        options: options.clone(),
                        picked: picked.map_or(0, |at| at + 1),
                    },
                )
            })
            .collect();
        out.push(PageSection {
            title: say(lang, "ownPetsTools"),
            rows,
        });
    }
    (out, targets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn catalog(enabled: bool) -> Value {
        json!({ "version": 1, "enabled": enabled, "assignments": { "codex": "0000000b" }, "pets": [
            { "id": "0000000a", "name": "Ana", "visible": false, "theme": "pebble", "size": "P:9" },
            { "id": "0000000b", "name": "Bia", "visible": true, "theme": "gone", "size": "P:9" },
        ]})
    }

    #[test]
    fn each_tool_has_the_pets_to_pick_from() {
        let themes = [("pebble".to_string(), "Pebble".to_string())];
        let tools = [("codex".to_string(), "Codex CLI".to_string())];
        let (off, _) = sections(Lang::English, &catalog(false), false, &themes, &tools);
        assert_eq!((off.len(), off[0].rows.len()), (1, 1));
        let (on, targets) = sections(Lang::English, &catalog(true), false, &themes, &tools);
        let rows: Vec<_> = on.iter().flat_map(|section| &section.rows).collect();
        assert!(rows.iter().enumerate().all(|(at, row)| row.id == at));
        assert_eq!(rows.len(), targets.len());
        let Input::Choice { options, picked } = &rows.last().unwrap().input else {
            panic!("not a choice");
        };
        assert_eq!((options.len(), *picked), (3, 2));
        assert_eq!(options[1..], ["Ana", "Bia"]);
        // A theme that is gone is still named.
        let Input::Choice { options, picked } = &on[2].rows[2].input else {
            panic!("not a choice");
        };
        assert_eq!(options[*picked], "gone");
        let (locked, _) = sections(Lang::English, &catalog(true), true, &themes, &tools);
        assert!(
            locked
                .iter()
                .flat_map(|it| &it.rows)
                .all(|row| !row.enabled)
        );
    }

    #[test]
    fn a_pet_follows_its_tool_and_celebrates_for_a_while() {
        use clawd_core::{Event, Machine, Rules};
        let catalog = catalog(true);
        assert_eq!(visible(&catalog).len(), 1);
        let mut machine = Machine::new(Rules::default(), 0);
        let shows = |machine: &Machine, waiting: &[String], now: f64| {
            let sessions = facts(&machine.snapshot().sessions);
            let facts = Facts {
                sessions: &sessions,
                waiting_permissions: waiting,
                quiet: false,
                main_sleeping: false,
                notifications_enabled: &|_| true,
            };
            let (name, until) = project("0000000b", &catalog, &facts, now);
            (state_of(&name), until)
        };
        let codex = |name: &str, state| Event::new("codex", "c", name, state);
        machine.on_event(codex("UserPromptSubmit", State::Thinking), 0);
        assert_eq!(shows(&machine, &[], 10.0).0, State::Thinking);
        machine.on_event(codex("Stop", State::Attention), 5_000);
        let (state, until) = shows(&machine, &[], 5_010.0);
        assert_eq!(state, State::Attention);
        let until = until.unwrap();
        assert!(until > 5_010.0);
        assert_eq!(shows(&machine, &[], until + 1.0).0, State::Idle);
        // What Claude Code does is the main pet's.
        let other = Event::new("claude-code", "a", "UserPromptSubmit", State::Thinking);
        machine.on_event(other, 60_000);
        assert_eq!(shows(&machine, &[], 60_010.0).0, State::Idle);
    }
}
