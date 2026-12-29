//! The Settings window's Theme tab and *Animation & sound*: their rows, made from the theme on
//! screen, and what each one does. Every change is shown on the pet at once.

use super::settings_window::{Target, say};
use super::{App, look_for, report, show_alert, with_app};
use crate::menu::{accessory_words, wardrobe};
use crate::settings::{Settings, export_overrides, import_overrides};
use crate::sounds::{Cue, KINDS, keep_picked};
use crate::themes::{Look, Skin};
use clawd_core::{Rules, State};
use platform::Thumb;
use platform::native::{
    Change, Input, Page, PageRow, PageSection, choose_file, choose_where_to_save, move_to_trash,
};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::Path;
use theme::overrides::{self, CAN_BE_OFF, TIMES};
use theme::{Accessory, Appearance, Card, Section, Slot, Theme, Tint};
use ui::Lang;

/// The longest fade the window offers, as the original's slider.
const LONGEST_FADE: f64 = 1_000.0;
/// How long a preview plays, in milliseconds.
const PREVIEW: (f64, f64, f64) = (800.0, 3_000.0, 6_000.0);

/// A row of the two tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ThemeRow {
    Pick,
    Variant,
    Appearance,
    Tint,
    Hat,
    Mouth,
    Holidays,
    Import,
    OpenFolder,
    Refresh,
    ImportPet,
    OpenPets,
    SyncPets,
    /// An official theme, by its place in the list.
    Official(usize),
    RefreshOfficial,
    Delete,
    Off(State),
    Resting,
    Slot,
    File,
    FadeIn,
    FadeOut,
    AutoReturn,
    Duration,
    Wide,
    Preview,
    ResetSlot,
    PickSound(Cue),
    PlaySound(Cue),
    ResetSound(Cue),
    OpenSounds,
    OpenAssets,
    Export,
    ImportChanges,
    ResetAll,
}

/// The rows of a page as they are made, and what each stands for.
struct Rows<'a> {
    lang: Lang,
    targets: &'a mut Vec<Target>,
    rows: Vec<PageRow>,
}

impl<'a> Rows<'a> {
    fn new(lang: Lang, targets: &'a mut Vec<Target>) -> Self {
        Self {
            lang,
            targets,
            rows: Vec::new(),
        }
    }

    fn add(&mut self, what: ThemeRow, label: &str, description: String, input: Input) {
        self.add_if(true, what, label, description, input);
    }

    fn add_if(
        &mut self,
        enabled: bool,
        what: ThemeRow,
        label: &str,
        description: String,
        input: Input,
    ) {
        self.rows.push(PageRow {
            id: self.targets.len(),
            label: say(self.lang, label),
            description,
            input,
            enabled,
        });
        self.targets.push(Target::Theme(what));
    }

    fn button(&mut self, enabled: bool, what: ThemeRow, label: &str, title: &str) {
        let title = Input::Button(say(self.lang, title));
        self.add_if(enabled, what, label, String::new(), title);
    }

    fn section(self, title: &str) -> PageSection {
        PageSection {
            title: say(self.lang, title),
            rows: self.rows,
        }
    }
}

const LOOKS: [(Appearance, &str); 3] = [
    (Appearance::System, "themeAppearanceFollowSystem"),
    (Appearance::Light, "themeAppearanceLight"),
    (Appearance::Dark, "themeAppearanceDark"),
];

fn tint_words(tint: Tint) -> &'static str {
    match tint {
        Tint::None => "tintNone",
        Tint::Midnight => "tintMidnight",
        Tint::Gold => "tintGold",
        Tint::Vaporwave => "tintVaporwave",
        Tint::Matcha => "tintMatcha",
        Tint::Mono => "tintMono",
    }
}

fn off_words(state: State) -> (&'static str, &'static str) {
    match state {
        State::Error => ("animMapErrorLabel", "animMapErrorDesc"),
        State::Notification => ("animMapNotificationLabel", "animMapNotificationDesc"),
        State::Sweeping => ("animMapSweepingLabel", "animMapSweepingDesc"),
        State::Carrying => ("animMapCarryingLabel", "animMapCarryingDesc"),
        _ => ("animMapAttentionLabel", "animMapAttentionDesc"),
    }
}

fn section_words(section: Section) -> &'static str {
    match section {
        Section::Work => "animOverridesSectionWork",
        Section::Idle => "animOverridesSectionIdle",
        Section::Interrupts => "animOverridesSectionInterrupts",
        Section::Sleep => "animOverridesSectionSleep",
        Section::Reactions => "animOverridesSectionReactions",
        Section::Mini => "animOverridesSectionMini",
    }
}

/// What the list calls an animation, such as `Work: Working (2 to 3 sessions)`.
fn card_name(lang: Lang, card: &Card) -> String {
    let name = match &card.slot {
        Slot::State(state) => say(lang, &format!("ownSlot:{state}")),
        Slot::Tier(group, _) => say(lang, &format!("ownSlot:{group}")),
        Slot::Idle(file) => format!("{} ({file})", say(lang, "ownSlot:idleAnimation")),
        Slot::Reaction(key) => {
            let first = key[..1].to_uppercase();
            say(lang, &format!("animReaction{first}{}", &key[1..]))
        }
    };
    let subagents = matches!(&card.slot, Slot::Tier(group, _) if group == "jugglingTiers");
    let count = card.sessions.map(|(from, to)| {
        let one = from == 1 && to == Some(1);
        let what = match (subagents, one) {
            (true, true) => "ownSubagent",
            (true, false) => "ownSubagents",
            (false, true) => "ownSession",
            (false, false) => "ownSessions",
        };
        let many = match to {
            Some(to) if to == from => from.to_string(),
            Some(to) => format!("{from}–{to}"),
            None => format!("{from}+"),
        };
        format!(" ({many} {})", say(lang, what))
    });
    let section = say(lang, section_words(card.section));
    format!("{section}: {name}{}", count.unwrap_or_default())
}

/// Whether the owner changed something in this animation; what is only switched off is not.
fn is_changed(overrides: &Value, card: &Card) -> bool {
    let entry = match &card.slot {
        Slot::State(state) => {
            if !overrides["timings"]["autoReturn"][state].is_null() {
                return true;
            }
            &overrides["states"][state]
        }
        Slot::Tier(group, file) => &overrides["tiers"][group][file],
        Slot::Idle(file) => &overrides["idleAnimations"][file],
        Slot::Reaction(key) => &overrides["reactions"][key],
    };
    let keys = entry.as_object().into_iter().flatten();
    let wide = &overrides["hitbox"]["wide"][&card.file];
    keys.filter(|(key, _)| *key != "disabled").count() > 0 || card.wide.is_some() && !wide.is_null()
}

/// All of one animation's changes undone.
fn without_changes(all: &Value, theme: &str, card: &Card) -> Result<Value, String> {
    use overrides::edit;
    let mut next = edit(all, theme, &card.slot, theme::Change::File(None))?;
    let no_fade = theme::Change::Fade {
        to: None,
        default: None,
    };
    next = edit(&next, theme, &card.slot, no_fade)?;
    if matches!(card.slot, Slot::State(_)) {
        next = edit(&next, theme, &card.slot, theme::Change::AutoReturn(None))?;
    }
    if card.duration.is_some() {
        next = edit(&next, theme, &card.slot, theme::Change::Duration(None))?;
    }
    if card.wide.is_some() {
        // The one picked may be gone from the theme, which then shows its own.
        let picked = match &card.slot {
            Slot::State(state) => &all[theme]["states"][state],
            Slot::Tier(group, file) => &all[theme]["tiers"][group][file],
            Slot::Idle(file) => &all[theme]["idleAnimations"][file],
            Slot::Reaction(key) => &all[theme]["reactions"][key],
        };
        let picked = picked["file"].as_str().unwrap_or(&card.file);
        for file in [picked, &card.file] {
            next = overrides::set_wide(&next, theme, file, None);
        }
    }
    Ok(next)
}

/// The theme's rules with the states the owner switched off.
pub(super) fn rules_for(settings: &Settings, theme: &Theme) -> Rules {
    Rules {
        off: (settings.overrides(&theme.id)).map_or_else(Vec::new, overrides::switched_off),
        ..theme.rules()
    }
}

/// The themes made ready only to be seen in the list, each as it was asked for.
#[derive(Default)]
pub(super) struct Previews {
    asked: RefCell<Vec<Asked>>,
}

struct Asked {
    id: String,
    look: Look,
    done: bool,
}

impl Previews {
    /// Tries again those that could not be made.
    fn forget_done(&self) {
        self.asked.borrow_mut().retain(|asked| !asked.done);
    }

    /// Whether it is still being made, and whether it has to be asked for.
    fn ask(&self, id: &str, look: &Look) -> (bool, bool) {
        let mut asked = self.asked.borrow_mut();
        if let Some(known) = asked.iter().find(|it| it.id == id && it.look == *look) {
            return (!known.done, false);
        }
        // Only its last look matters.
        asked.retain(|it| it.id != id);
        asked.push(Asked {
            id: id.to_owned(),
            look: look.clone(),
            done: false,
        });
        (true, true)
    }

    fn finish(&self, id: &str, look: &Look) {
        let mut asked = self.asked.borrow_mut();
        if let Some(it) = asked.iter_mut().find(|it| it.id == id && it.look == *look) {
            it.done = true;
        }
    }
}

impl App {
    /// Each theme with its pet at rest. One that was never used is converted first, one after
    /// the other off the main thread, and appears when it is ready.
    fn thumbs(&self, listed: &[theme::Listed]) -> Vec<Thumb> {
        let mut wanted = Vec::new();
        let thumbs = listed.iter().map(|theme| {
            if theme.problem.is_some() {
                return Thumb {
                    name: format!("{} ⚠", theme.name),
                    ..Thumb::default()
                };
            }
            let look = look_for(&self.settings.borrow(), &theme.id);
            let skin = self.themes.ready(&theme.id, &look);
            let pet = skin.and_then(|skin| skin.portrait(State::Idle));
            let mut waits = false;
            if pet.is_none() {
                let (is_made, is_new) = self.previews.ask(&theme.id, &look);
                waits = is_made;
                if is_new {
                    wanted.push((theme.id.clone(), look));
                }
            }
            Thumb {
                name: theme.name.clone(),
                pet,
                waits,
            }
        });
        let thumbs = thumbs.collect();
        if !wanted.is_empty() {
            let (themes, remote) = (self.themes.clone(), self.remote());
            std::thread::spawn(move || {
                for (id, look) in wanted {
                    if let Err(problem) = themes.prepare(&id, &look) {
                        eprintln!("the preview of theme {id}: {problem}");
                    }
                    with_app(remote.clone(), move |app| {
                        app.previews.finish(&id, &look);
                        app.refresh_settings();
                    });
                }
            });
        }
        thumbs
    }

    pub(super) fn theme_page(&self, lang: Lang) -> Page {
        let mut targets = Vec::new();
        let skin = self.pet.skin();
        let theme = &skin.theme;
        let settings = self.settings.borrow();

        let mut pick = Rows::new(lang, &mut targets);
        let listed = self.themes.list();
        // What was asked for, while it is made ready.
        let wanted = self.wanted.borrow();
        let picked = listed.iter().position(|theme| theme.id == *wanted);
        pick.add(
            ThemeRow::Pick,
            "sidebarTheme",
            say(lang, "ownThemePickDesc"),
            Input::Gallery {
                options: self.thumbs(&listed),
                picked: picked.unwrap_or(0),
            },
        );
        let mut sections = vec![pick.section("")];

        let mut own = Rows::new(lang, &mut targets);
        if theme.variants.len() > 1 {
            let at = theme.variants.iter().position(|v| v.id == theme.variant);
            own.add(
                ThemeRow::Variant,
                "ownVariant",
                say(lang, "ownVariantDesc"),
                Input::Choice {
                    options: theme.variants.iter().map(|v| v.name.clone()).collect(),
                    picked: at.unwrap_or(0),
                },
            );
        }
        if self.themes.has_dark(&skin) {
            let look = settings.appearance(&theme.id);
            own.add(
                ThemeRow::Appearance,
                "themeAppearanceTitle",
                say(lang, "themeAppearanceDesc"),
                Input::Choice {
                    options: LOOKS.iter().map(|(_, words)| say(lang, words)).collect(),
                    picked: LOOKS.iter().position(|(l, _)| *l == look).unwrap_or(0),
                },
            );
        }
        if theme.tints {
            let tint = settings.tint(&theme.id);
            own.add(
                ThemeRow::Tint,
                "ownColour",
                say(lang, "themePetColorDesc"),
                Input::Choice {
                    options: Tint::ALL.map(|tint| say(lang, tint_words(tint))).to_vec(),
                    picked: Tint::ALL.iter().position(|t| *t == tint).unwrap_or(0),
                },
            );
        }
        let worn = settings.worn(&theme.id);
        let mut wearable = |row, label, about, hats, now| {
            let choices = wardrobe(hats);
            let options = choices.iter().map(|one| say(lang, accessory_words(*one)));
            let input = Input::Menu {
                options: options.collect(),
                picked: choices.iter().position(|one| *one == now).unwrap_or(0),
            };
            own.add(row, label, say(lang, about), input);
        };
        if theme.accessories.is_some() {
            let about = "themePetAccessoryDesc";
            wearable(ThemeRow::Hat, "rowPetAccessory", about, true, worn.head);
        }
        if theme.mouth_accessories.is_some() {
            let about = "themePetMouthAccessoryDesc";
            wearable(
                ThemeRow::Mouth,
                "rowPetMouthAccessory",
                about,
                false,
                worn.mouth,
            );
        }
        if theme.accessories.is_some() {
            own.add(
                ThemeRow::Holidays,
                "rowHolidayAccessory",
                say(lang, "themeHolidayAccessoryDesc"),
                Input::Switch(settings.wears_for_holidays(&theme.id)),
            );
        }
        if !own.rows.is_empty() {
            sections.push(own.section("themeCustomize"));
        }

        let mut files = Rows::new(lang, &mut targets);
        files.add(
            ThemeRow::Import,
            "themeImportUserThemeZip",
            say(lang, "themeImportUserThemeZipHint"),
            Input::Button(say(lang, "ownImport")),
        );
        files.button(
            true,
            ThemeRow::OpenFolder,
            "themeOpenUserThemesFolder",
            "ownOpen",
        );
        files.button(true, ThemeRow::Refresh, "themeRefreshThemes", "ownRefresh");
        if skin.folder.is_some() {
            files.button(true, ThemeRow::Delete, "themeDeleteLabel", "ownDelete");
        }
        sections.push(files.section("themeGroupUserThemes"));

        let mut pets = Rows::new(lang, &mut targets);
        pets.button(true, ThemeRow::ImportPet, "themeImportPetZip", "ownImport");
        pets.button(
            true,
            ThemeRow::OpenPets,
            "themeOpenCodexPetsFolder",
            "ownOpen",
        );
        pets.button(
            true,
            ThemeRow::SyncPets,
            "themeRefreshImportedPets",
            "ownRefresh",
        );
        sections.push(pets.section("themeActionGroupCodexPets"));

        let (themes, away) = self.official_rows(lang);
        let mut official = Rows::new(lang, &mut targets);
        for (at, row) in themes.into_iter().enumerate() {
            let input = row
                .button
                .map_or_else(|| Input::Note(String::new()), Input::Button);
            official.add(ThemeRow::Official(at), &row.name, row.description, input);
        }
        official.add(
            ThemeRow::RefreshOfficial,
            "ownThemeList",
            away.unwrap_or_default(),
            Input::Button(say(lang, "ownRefresh")),
        );
        sections.push(official.section("themeGroupOfficialThemes"));
        self.theme_choices
            .replace(listed.into_iter().map(|theme| theme.id).collect());
        self.settings_rows.replace(targets);
        Page {
            title: say(lang, "sidebarTheme"),
            subtitle: say(lang, "themeSubtitle"),
            sections,
            ..Page::default()
        }
    }

    /// The animations of the theme on screen, and the one picked.
    fn cards(&self) -> (Vec<Card>, usize) {
        let theme = self.pet.skin().theme;
        let look = look_for(&self.settings.borrow(), &theme.id);
        let base = self.themes.unchanged(&theme.id, &look);
        let cards = theme::slots(base.as_ref().unwrap_or(&theme), &theme);
        let slot = self.anim_slot.borrow();
        let picked = cards
            .iter()
            .position(|card| Some(&card.slot) == slot.as_ref());
        (cards, picked.unwrap_or(0))
    }

    fn picked_card(&self) -> Option<Card> {
        let (mut cards, picked) = self.cards();
        (picked < cards.len()).then(|| cards.swap_remove(picked))
    }

    pub(super) fn animations_page(&self, lang: Lang) -> Page {
        let mut targets = Vec::new();
        let skin = self.pet.skin();
        let id = &skin.theme.id;
        let settings = self.settings.borrow();
        let nothing = json!({});
        let changes = settings.overrides(id).unwrap_or(&nothing);
        let (cards, picked) = self.cards();

        let mut list = Rows::new(lang, &mut targets);
        let name = |card: &Card| {
            let mark = if is_changed(changes, card) {
                " ●"
            } else {
                ""
            };
            format!("{}{mark}", card_name(lang, card))
        };
        list.add(
            ThemeRow::Slot,
            "ownAnimation",
            say(lang, "ownAnimationDesc"),
            Input::Choice {
                options: cards.iter().map(name).collect(),
                picked,
            },
        );
        if let Some(card) = cards.get(picked) {
            self.card_rows(card, is_changed(changes, card), &mut list);
        }
        let mut sections = vec![list.section("animOverridesSubtabAnimations")];

        let choices = skin.theme.idle_choices();
        if choices.len() > 1 {
            let resting = skin.theme.resting.as_deref();
            let name = |file: &str| match file == choices[0] {
                true => format!("{} ({file})", say(lang, "animIdleVisualThemeDefault")),
                false => file.to_owned(),
            };
            let mut idle = Rows::new(lang, &mut targets);
            idle.add(
                ThemeRow::Resting,
                "animIdleVisualLabel",
                say(lang, "animIdleVisualDesc"),
                Input::Choice {
                    options: choices.iter().map(|file| name(file)).collect(),
                    picked: (choices.iter().position(|file| Some(*file) == resting)).unwrap_or(0),
                },
            );
            sections.push(idle.section("animOverridesSectionIdle"));
        }

        let mut map = Rows::new(lang, &mut targets);
        let off = overrides::switched_off(changes);
        for state in CAN_BE_OFF {
            let (label, description) = off_words(state);
            let on = Input::Switch(!off.contains(&state));
            map.add(ThemeRow::Off(state), label, say(lang, description), on);
        }
        sections.push(map.section("animOverridesSubtabMap"));

        let mut sounds = Rows::new(lang, &mut targets);
        for (cue, label) in [
            (Cue::Complete, "soundOverridesLabelComplete"),
            (Cue::Confirm, "soundOverridesLabelConfirm"),
        ] {
            // The theme wants silence there.
            if !matches!(skin.theme.sounds.get(cue.name()), Some(Some(_))) {
                continue;
            }
            let picked = settings.picked_sound(id, cue.name());
            let file = picked.map(|(file, original)| original.unwrap_or(file).to_owned());
            sounds.add(
                ThemeRow::PickSound(cue),
                label,
                file.unwrap_or_else(|| say(lang, "ownThemeOwn")),
                Input::Button(say(lang, "soundOverridesChangeFile")),
            );
            sounds.button(true, ThemeRow::PlaySound(cue), "", "soundOverridesPreview");
            let changed = picked.is_some();
            sounds.button(
                changed,
                ThemeRow::ResetSound(cue),
                "",
                "soundOverridesReset",
            );
        }
        if !sounds.rows.is_empty() {
            sounds.button(
                true,
                ThemeRow::OpenSounds,
                "soundOverridesOpenDir",
                "ownOpen",
            );
            sections.push(sounds.section("soundOverridesSectionTitle"));
        }

        let mut files = Rows::new(lang, &mut targets);
        let any = !settings
            .overrides_of_all()
            .as_object()
            .is_none_or(|all| all.is_empty());
        if skin.folder.is_some() {
            files.button(
                true,
                ThemeRow::OpenAssets,
                "animOverridesOpenAssets",
                "ownOpen",
            );
        }
        files.button(any, ThemeRow::Export, "animOverridesExport", "ownExport");
        files.button(
            true,
            ThemeRow::ImportChanges,
            "animOverridesImport",
            "ownImport",
        );
        let changed = settings.overrides(id).is_some();
        files.button(
            changed,
            ThemeRow::ResetAll,
            "animOverridesResetAll",
            "ownRestore",
        );
        sections.push(files.section("animOverridesReplacementConfig"));
        self.settings_rows.replace(targets);
        Page {
            title: say(lang, "sidebarAnimOverrides"),
            subtitle: say(lang, "animMapSemanticsNote"),
            sections,
            ..Page::default()
        }
    }

    fn card_rows(&self, card: &Card, changed: bool, rows: &mut Rows) {
        let lang = rows.lang;
        let mut files = self.themes.drawings(&self.pet.theme());
        if !files.contains(&card.file) {
            files.insert(0, card.file.clone());
        }
        let name = |file: &String| match *file == card.own_file {
            true => format!("{file} ({})", say(lang, "ownThemeOwn")),
            false => file.clone(),
        };
        let about = match &card.borrows {
            Some(from) => {
                let from = say(lang, &format!("ownSlot:{from}"));
                say(lang, "ownBorrows").replace("{state}", &from)
            }
            None => say(lang, "ownAnimationFileDesc"),
        };
        rows.add(
            ThemeRow::File,
            "ownAnimationFile",
            about,
            Input::Choice {
                options: files.iter().map(name).collect(),
                picked: files.iter().position(|f| *f == card.file).unwrap_or(0),
            },
        );
        self.anim_files.replace(files);
        let [fade_in, fade_out] = card.fade;
        for (what, label, value) in [
            (ThemeRow::FadeIn, "animOverridesFadeIn", fade_in),
            (ThemeRow::FadeOut, "animOverridesFadeOut", fade_out),
        ] {
            let slider = Input::Slider {
                value,
                min: 0.0,
                max: LONGEST_FADE,
                step: 10.0,
                unit: "ms".into(),
            };
            rows.add(what, label, String::new(), slider);
        }
        let time = |value: f64| Input::Number {
            value,
            unit: "ms".into(),
            zero: String::new(),
        };
        let about = || say(lang, "ownStaysDesc");
        if let Some(value) = card.auto_return {
            let label = "animOverridesDuration";
            rows.add(ThemeRow::AutoReturn, label, about(), time(value));
        } else if let Some(value) = card.duration {
            let label = "animOverridesDurationIdle";
            rows.add(ThemeRow::Duration, label, about(), time(value));
        }
        if let Some(wide) = card.wide {
            let about = say(lang, "animOverridesWideHitboxDesc");
            let label = "animOverridesWideHitboxToggle";
            rows.add(ThemeRow::Wide, label, about, Input::Switch(wide));
        }
        rows.button(true, ThemeRow::Preview, "", "animOverridesPreview");
        rows.button(changed, ThemeRow::ResetSlot, "", "animOverridesReset");
    }

    /// Puts this on the head or in the mouth, or takes away what is there.
    pub(super) fn wear(&self, on_head: bool, accessory: Option<Accessory>) {
        let id = self.pet.theme();
        let mut worn = self.settings.borrow().worn(&id);
        match on_head {
            true => worn.head = accessory,
            false => worn.mouth = accessory,
        }
        let saved = self.settings.borrow_mut().set_worn(&id, worn);
        if self.explain_unsaved(saved) {
            self.apply_worn();
        }
    }

    /// The owner used a row of one of the two tabs.
    pub(super) fn theme_row_changed(&self, row: ThemeRow, change: Change) {
        let id = self.pet.theme();
        match (row, change) {
            (ThemeRow::Pick, Change::Pick(at)) => {
                let Some(id) = self.theme_choices.borrow().get(at).cloned() else {
                    return;
                };
                let listed = self.themes.list().into_iter().find(|theme| theme.id == id);
                match listed {
                    Some(theme) if theme.problem.is_none() => self.use_theme(id, true),
                    _ => self.explain_theme(&id),
                }
            }
            (ThemeRow::Variant, Change::Pick(at)) => {
                let variants = self.pet.skin().theme.variants;
                let Some(variant) = variants.get(at) else {
                    return;
                };
                let saved = self.settings.borrow_mut().set_variant(&id, &variant.id);
                if self.explain_unsaved(saved) {
                    self.use_theme(id, false);
                }
            }
            (ThemeRow::Appearance, Change::Pick(at)) => {
                let Some((look, _)) = LOOKS.get(at) else {
                    return;
                };
                let saved = self.settings.borrow_mut().set_appearance(&id, *look);
                if self.explain_unsaved(saved) {
                    self.use_theme(id, false);
                }
            }
            (ThemeRow::Tint, Change::Pick(at)) => {
                let Some(tint) = Tint::ALL.get(at) else {
                    return;
                };
                let saved = self.settings.borrow_mut().set_tint(&id, *tint);
                if self.explain_unsaved(saved) {
                    self.apply_tint();
                }
            }
            (row @ (ThemeRow::Hat | ThemeRow::Mouth), Change::Pick(at)) => {
                let hats = row == ThemeRow::Hat;
                if let Some(one) = wardrobe(hats).get(at) {
                    self.wear(hats, *one);
                }
            }
            (ThemeRow::Holidays, Change::Flag(on)) => {
                let saved = self.settings.borrow_mut().set_wears_for_holidays(&id, on);
                if self.explain_unsaved(saved) {
                    self.apply_worn();
                }
            }
            (ThemeRow::Import, Change::Press) => self.import_theme(),
            (ThemeRow::OpenFolder, Change::Press) => self.open_themes_folder(),
            (ThemeRow::Refresh, Change::Press) => {
                self.previews.forget_done();
                self.use_theme(id, false);
            }
            (ThemeRow::ImportPet, Change::Press) => self.import_pet_zip(),
            (ThemeRow::OpenPets, Change::Press) => self.open_pets_folder(),
            (ThemeRow::SyncPets, Change::Press) => self.sync_pets(),
            (ThemeRow::Official(at), Change::Press) => self.official_pressed(at),
            (ThemeRow::RefreshOfficial, Change::Press) => self.refresh_official(),
            (ThemeRow::Delete, Change::Press) => {
                let why = match self.package_of_theme(&id) {
                    Some(_) => "ownDeletePetDesc",
                    None => "ownDeleteThemeDesc",
                };
                self.ask_first("ownDeleteTheme", why, "ownDelete", move |app| {
                    app.delete_theme(&id);
                });
            }
            (ThemeRow::Off(state), Change::Flag(on)) => {
                let next = {
                    let settings = self.settings.borrow();
                    overrides::switch_off(settings.overrides_of_all(), &id, state.name(), !on)
                };
                let saved = next.map_err(std::io::Error::other).and_then(|next| {
                    let mut settings = self.settings.borrow_mut();
                    settings.set("themeOverrides", next)
                });
                // The drawings stay: only what is skipped changes.
                if self.explain_unsaved(saved) {
                    let rules = rules_for(&self.settings.borrow(), &self.pet.skin().theme);
                    self.update(|machine, now| machine.set_rules(rules, now));
                }
            }
            (ThemeRow::Resting, Change::Pick(at)) => {
                let theme = self.pet.skin().theme;
                let Some(file) = theme.idle_choices().get(at).map(|file| file.to_string()) else {
                    return;
                };
                let file = (at > 0).then_some(file);
                let saved = self.settings.borrow_mut().set_resting(&id, file.as_deref());
                if self.explain_unsaved(saved) {
                    self.use_theme(id, false);
                }
            }
            (ThemeRow::Slot, Change::Pick(at)) => {
                let slot = self.cards().0.get(at).map(|card| card.slot.clone());
                self.anim_slot.replace(slot);
            }
            (ThemeRow::Preview, Change::Press) => {
                let Some(card) = self.picked_card() else {
                    return;
                };
                let (least, usual, most) = PREVIEW;
                let time = card.duration.or(card.auto_return).unwrap_or(usual);
                let (time, now) = (time.clamp(least, most) as u64, self.now());
                self.reactions.borrow_mut().preview(card.file, time, now);
                self.refresh(None, now);
            }
            (ThemeRow::ResetSlot, Change::Press) => {
                let Some(card) = self.picked_card() else {
                    return;
                };
                self.change_theme(move |all, id| without_changes(all, id, &card));
            }
            (ThemeRow::Wide, Change::Flag(on)) => {
                let Some(card) = self.picked_card() else {
                    return;
                };
                self.change_theme(move |all, id| {
                    Ok(overrides::set_wide(all, id, &card.file, Some(on)))
                });
            }
            (
                ThemeRow::File
                | ThemeRow::FadeIn
                | ThemeRow::FadeOut
                | ThemeRow::AutoReturn
                | ThemeRow::Duration,
                change,
            ) => self.card_changed(row, change),
            (ThemeRow::PickSound(cue), Change::Press) => self.pick_sound(id, cue),
            (ThemeRow::PlaySound(cue), Change::Press) => {
                let skin = self.pet.skin();
                let settings = self.settings.borrow();
                let picked = settings.picked_sound(&id, cue.name()).map(|(file, _)| file);
                self.sounds.play_now(cue, &skin, picked, settings.volume());
            }
            (ThemeRow::ResetSound(cue), Change::Press) => self.keep_sound(&id, cue, None),
            (ThemeRow::OpenSounds, Change::Press) => {
                self.open_folder(&self.sounds.picked_folder(&id));
            }
            (ThemeRow::OpenAssets, Change::Press) => {
                if let Some(folder) = self.pet.skin().folder {
                    self.open_folder(&folder.join("assets"));
                }
            }
            (ThemeRow::Export, Change::Press) => self.export_changes(),
            (ThemeRow::ImportChanges, Change::Press) => self.import_changes(),
            (ThemeRow::ResetAll, Change::Press) => {
                self.ask_first("ownResetAsk", "ownResetAskDesc", "ownRestore", |app| {
                    app.change_theme(|all, id| Ok(overrides::reset(all, id)));
                });
            }
            _ => {}
        }
    }

    /// One of the controls of the animation picked.
    fn card_changed(&self, row: ThemeRow, change: Change) {
        let Some(card) = self.picked_card() else {
            return;
        };
        let [fade_in, fade_out] = card.fade;
        let fade = |to: [f64; 2]| theme::Change::Fade {
            to: Some(to),
            default: Some(card.own_fade),
        };
        let time = |time: f64| Some(time.round() as u64);
        let change = match (row, change) {
            (ThemeRow::File, Change::Pick(at)) => {
                let Some(file) = self.anim_files.borrow().get(at).cloned() else {
                    return;
                };
                theme::Change::File((file != card.own_file).then_some(file))
            }
            (ThemeRow::FadeIn, Change::Amount(time)) => fade([time, fade_out]),
            (ThemeRow::FadeOut, Change::Amount(time)) => fade([fade_in, time]),
            (ThemeRow::AutoReturn | ThemeRow::Duration, Change::Amount(amount)) => {
                let allowed = TIMES.0 as f64..=TIMES.1 as f64;
                if !allowed.contains(&amount.round()) {
                    let lang = self.lang();
                    let (title, why) = (say(lang, "ownNotChanged"), say(lang, "ownTimeRange"));
                    return show_alert(self.mtm, &title, &why);
                }
                match row {
                    ThemeRow::AutoReturn => theme::Change::AutoReturn(time(amount)),
                    _ => theme::Change::Duration(time(amount)),
                }
            }
            _ => return,
        };
        self.change_theme(move |all, id| overrides::edit(all, id, &card.slot, change.clone()));
    }

    /// Changes the theme on screen. It is made ready first, off the main thread if it needs a
    /// drawing converted, and saved only if it can be shown.
    fn change_theme(
        &self,
        change: impl Fn(&Value, &str) -> Result<Value, String> + Send + 'static,
    ) {
        let id = self.pet.theme();
        let next = change(self.settings.borrow().overrides_of_all(), &id);
        let next = match next {
            Ok(next) => next,
            Err(problem) => return self.explain_not_changed(&problem),
        };
        let mut look = look_for(&self.settings.borrow(), &id);
        look.overrides = next.get(&id).cloned();
        let (themes, remote) = (self.themes.clone(), self.remote());
        std::thread::spawn(move || {
            let ready = themes.prepare_as_asked(&id, &look).map(drop);
            with_app(remote, move |app| {
                // Something else may have changed meanwhile.
                let next =
                    ready.and_then(|()| change(app.settings.borrow().overrides_of_all(), &id));
                match next {
                    Ok(next) => app.save_changes(next),
                    Err(problem) => app.explain_not_changed(&problem),
                }
                app.refresh_settings();
            });
        });
    }

    fn explain_not_changed(&self, problem: &str) {
        show_alert(self.mtm, &say(self.lang(), "ownNotChanged"), problem);
    }

    fn save_changes(&self, all: Value) {
        let saved = self.settings.borrow_mut().set("themeOverrides", all);
        if self.explain_unsaved(saved) {
            self.use_theme(self.pet.theme(), false);
        }
    }

    fn pick_sound(&self, id: String, cue: Cue) {
        let (remote, folder) = (self.remote(), self.sounds.picked_folder(&id));
        let title = say(self.lang(), "soundOverridesChangeFile");
        choose_file(self.mtm, &title, &KINDS, move |from| {
            std::thread::spawn(move || {
                let name = from
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned());
                let kept = keep_picked(&from, &folder, cue);
                with_app(remote, move |app| match kept {
                    Ok(file) => app.keep_sound(&id, cue, Some((&file, name.as_deref()))),
                    Err(problem) => {
                        let title = say(app.lang(), "ownSoundNotChanged");
                        show_alert(app.mtm, &title, &problem);
                    }
                });
            });
        });
    }

    fn keep_sound(&self, id: &str, cue: Cue, file: Option<(&str, Option<&str>)>) {
        let next = {
            let settings = self.settings.borrow();
            overrides::set_sound(settings.overrides_of_all(), id, cue.name(), file)
        };
        let saved = self.settings.borrow_mut().set("themeOverrides", next);
        self.explain_unsaved(saved);
        self.refresh_settings();
    }

    fn export_changes(&self) {
        let title = say(self.lang(), "animOverridesExport");
        let weak = self.this.clone();
        choose_where_to_save(
            self.mtm,
            &title,
            "clawd-animation-overrides.json",
            move |to| {
                let Some(app) = weak.upgrade() else { return };
                let file = export_overrides(app.settings.borrow().overrides_of_all());
                app.explain_not_moved(std::fs::write(to, file).map_err(|error| error.to_string()));
            },
        );
    }

    fn import_changes(&self) {
        let title = say(self.lang(), "animOverridesImport");
        let weak = self.this.clone();
        choose_file(self.mtm, &title, &["json"], move |from| {
            let Some(app) = weak.upgrade() else { return };
            let next = read_small(&from)
                .and_then(|text| import_overrides(app.settings.borrow().overrides_of_all(), &text));
            match next {
                Ok(next) => app.save_changes(next),
                Err(problem) => app.explain_not_moved(Err(problem)),
            }
            app.refresh_settings();
        });
    }

    fn explain_not_moved(&self, result: Result<(), String>) {
        if let Err(problem) = result {
            show_alert(self.mtm, &say(self.lang(), "ownChangesNotMoved"), &problem);
        }
    }

    /// To the Trash. The pet goes back to the app's own theme first, so nothing on screen
    /// needs the files.
    fn delete_theme(&self, id: &str) {
        let Some(folder) = self.pet.skin().folder.filter(|_| self.pet.theme() == id) else {
            return;
        };
        let package = self.package_of_theme(id);
        if !self.leave_theme(id) {
            return;
        }
        if self.explain_unsaved(move_to_trash(&folder)) {
            if let Some(package) = package {
                self.trash_package(&package);
            }
            let forgotten = self.settings.borrow_mut().forget_theme(id);
            self.explain_unsaved(forgotten);
        }
    }

    /// Shows the app's own theme if this one is on screen; returns whether it is not any more.
    pub(super) fn leave_theme(&self, id: &str) -> bool {
        if self.pet.theme() == id {
            self.theme_changed_to(Skin::fallback());
        }
        self.pet.theme() != id
    }

    fn theme_changed_to(&self, skin: Skin) {
        let id = skin.theme.id.clone();
        self.wanted.replace(id.clone());
        self.theme_prepared(&id, Ok(skin), true);
    }

    pub(super) fn open_folder(&self, folder: &Path) {
        let open = || {
            std::fs::create_dir_all(folder)?;
            platform::native::open_folder(folder)
        };
        report(open());
    }
}

/// A file of changes is a few kilobytes; one that is not is not read.
fn read_small(file: &Path) -> Result<String, String> {
    const MOST: u64 = 4 * 1024 * 1024;
    let size = std::fs::metadata(file).map_err(|error| error.to_string())?;
    if size.len() > MOST {
        return Err("larger than 4 MB".into());
    }
    std::fs::read_to_string(file).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use theme::overrides::edit;

    fn cards() -> Vec<Card> {
        let theme = Skin::fallback().theme;
        theme::slots(&theme, &theme)
    }

    #[test]
    fn a_preview_is_asked_for_once_for_each_look() {
        let (previews, plain) = (Previews::default(), Look::default());
        let dark = Look {
            dark: true,
            ..Look::default()
        };
        assert_eq!(previews.ask("a", &plain), (true, true));
        assert_eq!(previews.ask("a", &plain), (true, false));
        previews.finish("a", &plain);
        assert_eq!(previews.ask("a", &plain), (false, false), "it failed");
        assert_eq!(previews.ask("a", &dark), (true, true));
        // The look before ends too late.
        previews.finish("a", &plain);
        assert_eq!(previews.ask("a", &dark), (true, false));
        previews.finish("a", &dark);
        previews.forget_done();
        assert_eq!(previews.ask("a", &dark), (true, true));
    }

    #[test]
    fn each_animation_has_a_name_of_its_own_in_both_languages() {
        for lang in [Lang::English, Lang::Portuguese] {
            let names: Vec<_> = cards().iter().map(|card| card_name(lang, card)).collect();
            assert!(names.len() > 20, "{names:?}");
            // A word that is missing shows its key.
            for name in &names {
                assert!(
                    !name.contains("ownSlot") && !name.contains("animReaction"),
                    "{name}"
                );
            }
            let unique: BTreeSet<_> = names.iter().collect();
            assert_eq!(unique.len(), names.len(), "{names:?}");
        }
        for name in [
            "mini-peek-hold",
            "mini-working",
            "roam",
            "executing",
            "waking",
        ] {
            assert!(ui::text(Lang::English, &format!("ownSlot:{name}")).is_some());
        }
    }

    /// A word that is missing shows its key in the window.
    #[test]
    fn every_word_of_the_tabs_exists() {
        let source = include_str!("theme_tabs.rs");
        let code = source.split("#[cfg(test)]").next().unwrap();
        let prefixes = [
            "own",
            "anim",
            "theme",
            "sound",
            "tint",
            "sidebar",
            "accessory",
            "row",
        ];
        let words: BTreeSet<_> = (code.split('"').skip(1).step_by(2))
            .filter(|word| prefixes.iter().any(|prefix| word.starts_with(prefix)))
            .filter(|word| word.chars().all(char::is_alphanumeric))
            .filter(|word| word.chars().any(char::is_uppercase) && *word != "themeOverrides")
            .collect();
        assert!(words.len() > 60, "{words:?}");
        for word in words {
            for lang in [Lang::English, Lang::Portuguese] {
                assert!(ui::text(lang, word).is_some(), "{word}");
            }
        }
    }

    #[test]
    fn a_reset_undoes_all_but_the_switch() {
        for card in cards() {
            let start = overrides::switch_off(&json!({}), "t", "error", true).unwrap();
            let file = theme::Change::File(Some("x.svg".into()));
            let mut all = edit(&start, "t", &card.slot, file).unwrap();
            let fade = theme::Change::Fade {
                to: Some([1.0, 2.0]),
                default: None,
            };
            all = edit(&all, "t", &card.slot, fade).unwrap();
            if card.duration.is_some() {
                let time = theme::Change::Duration(Some(900));
                all = edit(&all, "t", &card.slot, time).unwrap();
            }
            if card.auto_return.is_some() {
                let time = theme::Change::AutoReturn(Some(900));
                all = edit(&all, "t", &card.slot, time).unwrap();
            }
            if card.wide.is_some() {
                all = overrides::set_wide(&all, "t", &card.file, Some(true));
            }
            assert!(is_changed(&all["t"], &card), "{card:?}");
            let after = without_changes(&all, "t", &card).unwrap();
            assert_eq!(after, start, "{card:?}");
            assert!(!is_changed(&after["t"], &card), "{card:?}");
            if card.wide.is_some() {
                let file = theme::Change::File(Some("gone.svg".into()));
                let all = edit(&start, "t", &card.slot, file).unwrap();
                let all = overrides::set_wide(&all, "t", "gone.svg", Some(true));
                assert_eq!(without_changes(&all, "t", &card).unwrap(), start);
            }
        }
    }
}
