use crate::tools::Tool;
use agents::claude::HookStatus;
use agents::install::Status as ToolStatus;
use clawd_core::automation::Mode;
use clawd_core::meeting::DURATIONS_MIN;
use platform::MenuItem;
use theme::Listed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Sleep,
    Wake,
    /// Meeting mode for this many minutes.
    Meeting(u32),
    EndMeeting,
    Mute(bool),
    /// Hide permission bubbles, or show them again.
    HideBubbles(bool),
    Automation(Mode),
    /// Show the pet, or hide it.
    ShowPet(bool),
    /// Enter, or leave.
    Mini(bool),
    /// Turn free roam on, or off.
    Roam(bool),
    ChooseArea,
    /// Turn gravity on, or off.
    Gravity(bool),
    /// Throws go on into the next display, or stop at the sides.
    ThrowAcross(bool),
    /// This percent of the display's long side.
    Size(u8),
    /// Keep the size in points across displays, or not.
    KeepSize(bool),
    /// To the middle of this display, counted as `Moving::displays` counts them.
    SendToDisplay(usize),
    BringToPrimary,
    /// Above every window, or among them.
    OnTop(bool),
    HideInFullscreen(bool),
    Tint(theme::Tint),
    /// On the head, or else in the mouth.
    Wear(bool, Option<theme::Accessory>),
    HolidayHats(bool),
    RemoveArea,
    UseTheme(String),
    ExplainTheme(String),
    /// One of the shown theme's variants.
    Variant(String),
    Appearance(theme::Appearance),
    ImportTheme,
    OpenThemesFolder,
    InstallHooks,
    RemoveHooks,
    ExplainHooks,
    /// Install or repair this agent's hooks or plugin.
    Connect(String),
    /// Remove them.
    Disconnect(String),
    /// Why this agent's files are left alone.
    ExplainTool(String),
    Doctor,
    OpenDashboard,
    OpenSettings,
    Quit,
}

/// The items that move the pet.
#[derive(Clone, Debug, Default)]
pub struct Moving {
    /// `None` when the theme has no mini mode.
    pub mini: Option<bool>,
    pub roams: bool,
    pub gravity: bool,
    pub throws_across: bool,
    /// Percent of the display's long side.
    pub size: f64,
    pub keep_size: bool,
    /// Width and height of each display, the primary first.
    pub displays: Vec<[f64; 2]>,
    /// The one the pet is on.
    pub on_display: usize,
    pub on_top: bool,
    pub hides_in_fullscreen: bool,
    /// `None` when the theme does not allow colours.
    pub tint: Option<theme::Tint>,
    pub wardrobe: Wardrobe,
    /// The shown theme's variants, the default first.
    pub variants: Vec<theme::Variant>,
    pub variant: String,
    /// `None` when the theme has no dark drawings.
    pub appearance: Option<theme::Appearance>,
    /// The pet fits in the work area.
    pub can_choose_area: bool,
    pub has_area: bool,
}

/// What the pet can wear, and does.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wardrobe {
    /// Whether the theme has a place for them.
    pub hats: bool,
    pub mouth: bool,
    pub worn: theme::Worn,
    /// Holidays bring their own hat.
    pub holidays: bool,
}

/// How things stand, for the items that change with it.
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub asleep: bool,
    pub muted: bool,
    pub portuguese: bool,
    /// While meeting mode is on: when it ends, as the clock shows it.
    pub meeting_until: Option<String>,
    pub bubbles_hidden: bool,
    pub automation: Mode,
    /// Hidden by the owner or by meeting mode.
    pub pet_hidden: bool,
}

#[derive(Default)]
pub struct Menu {
    pub items: Vec<MenuItem>,
    /// In the order in which `MenuItem` counts them.
    pub actions: Vec<Action>,
    portuguese: bool,
}

impl Menu {
    /// In English, with everything else off. `hooks` is `None` until they were checked.
    #[cfg(test)]
    pub fn new(
        asleep: bool,
        muted: bool,
        themes: Vec<Listed>,
        current: &str,
        hooks: Option<&HookStatus>,
        moving: Moving,
    ) -> Self {
        let status = Status {
            asleep,
            muted,
            ..Status::default()
        };
        Self::build(&status, themes, current, hooks, &[], moving)
    }

    /// Grouped as the original's menus are: state, noise, work, the pet, its theme, the hooks,
    /// the app and quit, with a line between groups.
    pub fn build(
        status: &Status,
        themes: Vec<Listed>,
        current: &str,
        hooks: Option<&HookStatus>,
        tools: &[Tool],
        moving: Moving,
    ) -> Self {
        let mut menu = Self::in_language(status.portuguese);
        let t = |en: &'static str, pt: &'static str| if status.portuguese { pt } else { en };

        if status.asleep {
            menu.add(t("Wake Clawd", "Acordar o Clawd"), Action::Wake);
        } else {
            menu.add(
                t("Sleep (Do Not Disturb)", "Dormir (Não Perturbe)"),
                Action::Sleep,
            );
        }
        if let Some(until) = &status.meeting_until {
            let title = if status.portuguese {
                format!("Encerrar modo reunião (até {until})")
            } else {
                format!("End Meeting Mode (until {until})")
            };
            menu.add(&title, Action::EndMeeting);
        } else {
            let mut times = menu.sub();
            for minutes in DURATIONS_MIN {
                let title = match (minutes, status.portuguese) {
                    (30, false) => "Hide for 30 Minutes",
                    (60, false) => "Hide for 1 Hour",
                    (_, false) => "Hide for 2 Hours",
                    (30, true) => "Ocultar por 30 minutos",
                    (60, true) => "Ocultar por 1 hora",
                    (_, true) => "Ocultar por 2 horas",
                };
                times.add(title, Action::Meeting(minutes));
            }
            menu.add_submenu(t("Meeting Mode", "Modo reunião"), times);
        }
        if let Some(on) = moving.mini {
            menu.add_checked(t("Mini Mode", "Modo mini"), on, Action::Mini(!on));
        }

        menu.separate();
        let hidden = status.bubbles_hidden;
        let title = t("Hide Bubbles", "Ocultar balões");
        menu.add_checked(title, hidden, Action::HideBubbles(!hidden));
        let muted = status.muted;
        let title = t("Sound Effects", "Efeitos sonoros");
        menu.add_checked(title, !muted, Action::Mute(!muted));

        menu.separate();
        let mut modes = menu.sub();
        for mode in [Mode::Off, Mode::AutoTools, Mode::Unattended] {
            let name = mode_name(mode, status.portuguese);
            modes.add_checked(name, mode == status.automation, Action::Automation(mode));
        }
        let name = mode_name(status.automation, status.portuguese);
        let title = format!(
            "{}: {name}",
            t("Permission handling", "Tratamento de permissões")
        );
        menu.add_submenu(&title, modes);

        menu.separate();
        menu.pet_items(&moving);

        menu.separate();
        menu.add_submenu(t("Theme", "Tema"), menu.themes(themes, current, &moving));

        menu.separate();
        match hooks {
            None => {}
            Some(HookStatus::Missing) => {
                let title = t(
                    "Install Claude Code Hooks",
                    "Instalar os hooks do Claude Code",
                );
                menu.add(title, Action::InstallHooks);
            }
            Some(HookStatus::Partial) => {
                let title = t(
                    "Repair Claude Code Hooks",
                    "Reparar os hooks do Claude Code",
                );
                menu.add(title, Action::InstallHooks);
                let title = t(
                    "Remove Claude Code Hooks",
                    "Remover os hooks do Claude Code",
                );
                menu.add(title, Action::RemoveHooks);
            }
            Some(HookStatus::Installed) => {
                let title = t(
                    "Remove Claude Code Hooks",
                    "Remover os hooks do Claude Code",
                );
                menu.add(title, Action::RemoveHooks);
            }
            Some(HookStatus::Unreadable(_)) => {
                let title = t(
                    "Claude Code Hooks: Problem…",
                    "Hooks do Claude Code: problema…",
                );
                menu.add(title, Action::ExplainHooks);
            }
        }

        menu.tool_items(tools);

        menu.separate();
        menu.add(t("Open Dashboard", "Abrir o painel"), Action::OpenDashboard);
        menu.add(t("Settings…", "Configurações…"), Action::OpenSettings);

        menu.separate();
        if status.pet_hidden {
            menu.add(t("Show Pet", "Mostrar o pet"), Action::ShowPet(true));
        } else {
            menu.add(t("Hide Pet", "Ocultar o pet"), Action::ShowPet(false));
        }

        menu.separate();
        menu.add(t("Quit", "Sair"), Action::Quit);
        menu
    }

    fn in_language(portuguese: bool) -> Self {
        Self {
            portuguese,
            ..Self::default()
        }
    }

    fn sub(&self) -> Self {
        Self::in_language(self.portuguese)
    }

    fn t(&self, en: &'static str, pt: &'static str) -> &'static str {
        if self.portuguese { pt } else { en }
    }

    /// How the pet moves and where it is.
    /// *AI Coding Tools*: each agent on this Mac, connected or not, and Doctor.
    fn tool_items(&mut self, tools: &[Tool]) {
        let pt = self.portuguese;
        let t = |en: &'static str, pt_text: &'static str| if pt { pt_text } else { en };
        let mut sub = self.sub();
        for tool in tools {
            let id = tool.id.to_owned();
            let mut items = sub.sub();
            match &tool.status {
                ToolStatus::Missing => {
                    items.add(t("Connect", "Conectar"), Action::Connect(id));
                }
                ToolStatus::Partial => {
                    items.add(t("Repair", "Reparar"), Action::Connect(id.clone()));
                    items.add(t("Disconnect", "Desconectar"), Action::Disconnect(id));
                }
                ToolStatus::Installed => {
                    items.add(t("Disconnect", "Desconectar"), Action::Disconnect(id));
                }
                ToolStatus::Unreadable(_) => {
                    items.add(t("Problem…", "Problema…"), Action::ExplainTool(id));
                }
                ToolStatus::NoAgent => continue,
            }
            let state = match tool.status {
                ToolStatus::Installed => t("connected", "conectado"),
                ToolStatus::Partial => t("needs repair", "precisa de reparo"),
                ToolStatus::Unreadable(_) => t("problem", "problema"),
                _ => t("not connected", "não conectado"),
            };
            sub.add_submenu(&format!("{} ({state})", tool.name), items);
        }
        if !tools.is_empty() {
            sub.separate();
        }
        sub.add(t("Doctor…", "Doctor…"), Action::Doctor);
        self.add_submenu(t("AI Coding Tools", "Ferramentas de IA para código"), sub);
    }

    fn pet_items(&mut self, moving: &Moving) {
        let roams = moving.roams;
        let title = self.t("Free Roam", "Passeio livre");
        self.add_checked(title, roams, Action::Roam(!roams));
        if moving.can_choose_area {
            let title = self.t("Choose Roam Area…", "Escolher a área de passeio…");
            self.add(title, Action::ChooseArea);
        }
        if moving.has_area {
            let title = self.t("Remove Roam Area", "Remover a área de passeio");
            self.add(title, Action::RemoveArea);
        }
        let falls = moving.gravity;
        let title = self.t("Gravity", "Gravidade");
        self.add_checked(title, falls, Action::Gravity(!falls));
        if falls && moving.displays.len() > 1 {
            let across = moving.throws_across;
            let title = self.t(
                "    ↳ Throw Across Displays",
                "    ↳ Arremessar entre telas",
            );
            self.add_checked(title, across, Action::ThrowAcross(!across));
        }
        let sizes = self.sizes(moving.size, moving.keep_size);
        self.add_submenu(self.t("Size", "Tamanho"), sizes);
        if let Some(current) = moving.tint {
            let mut tints = self.sub();
            for tint in theme::Tint::ALL {
                let name = tint_name(tint, self.portuguese);
                tints.add_checked(name, tint == current, Action::Tint(tint));
            }
            self.add_submenu(self.t("Color", "Cor"), tints);
        }
        if moving.wardrobe.hats || moving.wardrobe.mouth {
            let accessories = self.accessories(moving.wardrobe);
            self.add_submenu(self.t("Accessories", "Acessórios"), accessories);
        }
        // Mini mode keeps the pet on its edge.
        if moving.mini != Some(true) {
            if moving.displays.len() > 1 {
                let displays = self.displays(&moving.displays, moving.on_display);
                self.add_submenu(self.t("Send to Display", "Enviar para a tela"), displays);
            }
            let title = self.t(
                "Bring to Primary Display",
                "Trazer o pet para a tela principal",
            );
            self.add(title, Action::BringToPrimary);
        }
        let on_top = moving.on_top;
        let title = self.t("Always on Top", "Sempre na frente");
        self.add_checked(title, on_top, Action::OnTop(!on_top));
        // Below other windows, it hides in fullscreen anyway.
        if on_top {
            let hides = moving.hides_in_fullscreen;
            let title = self.t("Hide in Fullscreen", "Ocultar em tela cheia");
            self.add_checked(title, hides, Action::HideInFullscreen(!hides));
        }
    }

    fn displays(&self, sizes: &[[f64; 2]], on: usize) -> Self {
        let mut menu = self.sub();
        for (at, [w, h]) in sizes.iter().enumerate() {
            let n = at + 1;
            let name = match (at, self.portuguese) {
                (0, false) => format!("Display {n} (Primary)"),
                (_, false) => format!("Display {n}"),
                (0, true) => format!("Tela {n} (principal)"),
                (_, true) => format!("Tela {n}"),
            };
            // The one it is on is marked; choosing it does nothing.
            menu.add_checked(
                &format!("{name}  {w}×{h}"),
                at == on,
                Action::SendToDisplay(at),
            );
        }
        menu
    }

    fn sizes(&self, size: f64, keep: bool) -> Self {
        let mut menu = self.sub();
        for step in platform::SIZE_STEPS {
            // Whole steps, so they fit in the action.
            let percent = step as u8;
            menu.add_checked(&format!("{percent}%"), size == step, Action::Size(percent));
        }
        let title = self.t("Keep Size Across Displays", "Manter o tamanho entre telas");
        menu.add_checked(title, keep, Action::KeepSize(!keep));
        menu
    }

    fn themes(&self, themes: Vec<Listed>, current: &str, moving: &Moving) -> Self {
        let mut menu = self.sub();
        for Listed { id, name, problem } in themes {
            if problem.is_some() {
                let problem = self.t("Problem", "problema");
                menu.add(&format!("{name}: {problem}…"), Action::ExplainTheme(id));
                continue;
            }
            menu.add_checked(&name, id == current, Action::UseTheme(id));
        }
        if moving.variants.len() > 1 {
            let mut variants = self.sub();
            for theme::Variant { id, name } in &moving.variants {
                let action = Action::Variant(id.clone());
                variants.add_checked(name, *id == moving.variant, action);
            }
            menu.add_submenu(self.t("Variant", "Variante"), variants);
        }
        if let Some(current) = moving.appearance {
            let mut looks = self.sub();
            for look in theme::Appearance::ALL {
                let name = appearance_name(look, self.portuguese);
                looks.add_checked(name, look == current, Action::Appearance(look));
            }
            menu.add_submenu(self.t("Appearance", "Aparência"), looks);
        }
        menu.add(
            self.t("Import Theme…", "Importar tema…"),
            Action::ImportTheme,
        );
        let title = self.t("Open Themes Folder", "Abrir a pasta de temas");
        menu.add(title, Action::OpenThemesFolder);
        menu
    }

    fn add(&mut self, title: &str, action: Action) {
        self.add_checked(title, false, action);
    }

    fn add_checked(&mut self, title: &str, checked: bool, action: Action) {
        self.items.push(MenuItem::Action {
            title: title.to_string(),
            checked,
        });
        self.actions.push(action);
    }

    fn accessories(&self, state: Wardrobe) -> Self {
        let lang = match self.portuguese {
            true => ui::Lang::Portuguese,
            false => ui::Lang::English,
        };
        let say = |key| ui::text(lang, key).unwrap_or(key);
        let mut menu = self.sub();
        let worn = state.worn;
        if state.hats {
            for hat in wardrobe(true) {
                let name = say(accessory_words(hat));
                menu.add_checked(name, hat == worn.head, Action::Wear(true, hat));
            }
        }
        if state.mouth {
            menu.separate();
            for one in wardrobe(false).into_iter().flatten() {
                let on = worn.mouth == Some(one);
                let next = (!on).then_some(one);
                let name = say(accessory_words(Some(one)));
                menu.add_checked(name, on, Action::Wear(false, next));
            }
        }
        if state.hats {
            menu.separate();
            let on = state.holidays;
            menu.add_checked(say("rowHolidayAccessory"), on, Action::HolidayHats(!on));
        }
        menu
    }

    fn add_submenu(&mut self, title: &str, menu: Self) {
        self.items.push(MenuItem::Submenu {
            title: title.to_string(),
            items: menu.items,
        });
        self.actions.extend(menu.actions);
    }

    /// A line before the next group, never two in a row and never first.
    fn separate(&mut self) {
        if !matches!(self.items.last(), None | Some(MenuItem::Separator)) {
            self.items.push(MenuItem::Separator);
        }
    }
}

/// As the original names the modes.
fn mode_name(mode: Mode, portuguese: bool) -> &'static str {
    match (mode, portuguese) {
        (Mode::Off, false) => "Ask every time",
        (Mode::AutoTools, false) => "Question prompts only",
        (Mode::Unattended, false) => "Auto-approve",
        (Mode::Off, true) => "Perguntar sempre",
        (Mode::AutoTools, true) => "Somente perguntas",
        (Mode::Unattended, true) => "Aprovar automaticamente",
    }
}

pub(crate) fn accessory_words(accessory: Option<theme::Accessory>) -> &'static str {
    match accessory {
        None => "accessoryNone",
        Some(theme::Accessory::CowboyHat) => "accessoryCowboyHat",
        Some(theme::Accessory::WesternCowboyHat) => "accessoryWesternCowboyHat",
        Some(theme::Accessory::PartyHat) => "accessoryPartyHat",
        Some(theme::Accessory::WizardHat) => "accessoryWizardHat",
        Some(theme::Accessory::TopHat) => "accessoryTopHat",
        Some(theme::Accessory::SantaHat) => "accessorySantaHat",
        Some(theme::Accessory::PumpkinHat) => "accessoryPumpkinHat",
        Some(theme::Accessory::Halo) => "accessoryHalo",
        Some(theme::Accessory::Cigarette) => "accessoryCigarette",
    }
}

/// What can go on the head, or in the mouth; first nothing.
pub(crate) fn wardrobe(hats: bool) -> Vec<Option<theme::Accessory>> {
    let own = theme::Accessory::ALL
        .into_iter()
        .filter(|one| one.is_hat() == hats);
    std::iter::once(None).chain(own.map(Some)).collect()
}

fn tint_name(tint: theme::Tint, portuguese: bool) -> &'static str {
    use theme::Tint;
    if !portuguese {
        return tint.label();
    }
    match tint {
        Tint::None => "Padrão",
        Tint::Midnight => "Meia-noite",
        Tint::Gold => "Dourado",
        Tint::Vaporwave => "Vaporwave",
        Tint::Matcha => "Matcha",
        Tint::Mono => "Monocromático",
    }
}

fn appearance_name(look: theme::Appearance, portuguese: bool) -> &'static str {
    use theme::Appearance;
    if !portuguese {
        return look.label();
    }
    match look {
        Appearance::System => "Seguir o sistema",
        Appearance::Light => "Claro",
        Appearance::Dark => "Escuro",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(asleep: bool, hooks: Option<&HookStatus>) -> Menu {
        Menu::new(
            asleep,
            false,
            Vec::new(),
            "",
            None.or(hooks),
            Moving::default(),
        )
    }

    fn with(moving: Moving) -> Menu {
        Menu::new(false, false, Vec::new(), "", None, moving)
    }

    /// Every action item, submenus included, in the order the actions count them.
    fn flat(items: &[MenuItem]) -> Vec<(&str, bool)> {
        let mut out = Vec::new();
        for item in items {
            match item {
                MenuItem::Action { title, checked } => out.push((title.as_str(), *checked)),
                MenuItem::Submenu { items, .. } => out.extend(flat(items)),
                MenuItem::Separator | MenuItem::Label { .. } => {}
            }
        }
        out
    }

    /// The item of an action, and whether it is checked.
    fn item(menu: &Menu, action: &Action) -> (String, bool) {
        let at = menu.actions.iter().position(|a| a == action);
        let (title, checked) = flat(&menu.items)[at.expect("the action")];
        (title.to_owned(), checked)
    }

    /// Titles at the top level; a submenu by its title, a line as `—`.
    fn top(items: &[MenuItem]) -> Vec<&str> {
        (items.iter())
            .map(|item| match item {
                MenuItem::Action { title, .. }
                | MenuItem::Submenu { title, .. }
                | MenuItem::Label { title } => title.as_str(),
                MenuItem::Separator => "—",
            })
            .collect()
    }

    fn submenu<'a>(menu: &'a Menu, name: &str) -> &'a [MenuItem] {
        (menu.items.iter())
            .find_map(|item| match item {
                MenuItem::Submenu { title, items } if title.starts_with(name) => Some(items),
                _ => None,
            })
            .expect("the submenu")
    }

    #[test]
    fn every_item_has_its_action() {
        let menu = with(Moving {
            mini: Some(false),
            tint: Some(theme::Tint::Gold),
            wardrobe: Wardrobe {
                hats: true,
                mouth: true,
                ..Wardrobe::default()
            },
            displays: vec![[1.0, 1.0], [2.0, 2.0]],
            can_choose_area: true,
            has_area: true,
            ..Moving::default()
        });
        assert_eq!(flat(&menu.items).len(), menu.actions.len());
    }

    #[test]
    fn grouped_as_the_original() {
        let status = Status {
            pet_hidden: false,
            ..Status::default()
        };
        let menu = Menu::build(
            &status,
            Vec::new(),
            "",
            Some(&HookStatus::Installed),
            &[],
            Moving {
                mini: Some(false),
                ..Moving::default()
            },
        );
        assert_eq!(
            top(&menu.items),
            [
                "Sleep (Do Not Disturb)",
                "Meeting Mode",
                "Mini Mode",
                "—",
                "Hide Bubbles",
                "Sound Effects",
                "—",
                "Permission handling: Ask every time",
                "—",
                "Free Roam",
                "Gravity",
                "Size",
                "Bring to Primary Display",
                "Always on Top",
                "—",
                "Theme",
                "—",
                "Remove Claude Code Hooks",
                "AI Coding Tools",
                "—",
                "Open Dashboard",
                "Settings…",
                "—",
                "Hide Pet",
                "—",
                "Quit"
            ]
        );
    }

    #[test]
    fn in_portuguese() {
        let status = Status {
            portuguese: true,
            asleep: true,
            meeting_until: Some("14:30".into()),
            automation: Mode::AutoTools,
            pet_hidden: true,
            ..Status::default()
        };
        let menu = Menu::build(&status, Vec::new(), "", None, &[], Moving::default());
        let top = top(&menu.items);
        for title in [
            "Acordar o Clawd",
            "Encerrar modo reunião (até 14:30)",
            "Ocultar balões",
            "Efeitos sonoros",
            "Tratamento de permissões: Somente perguntas",
            "Passeio livre",
            "Tema",
            "Mostrar o pet",
            "Sair",
        ] {
            assert!(top.contains(&title), "{title} in {top:?}");
        }
    }

    #[test]
    fn meeting_mode_offers_times_or_its_end() {
        let off = menu(false, None);
        assert_eq!(
            flat(submenu(&off, "Meeting Mode")),
            [
                ("Hide for 30 Minutes", false),
                ("Hide for 1 Hour", false),
                ("Hide for 2 Hours", false)
            ]
        );
        assert!(off.actions.contains(&Action::Meeting(120)));
        let status = Status {
            meeting_until: Some("09:05".into()),
            ..Status::default()
        };
        let on = Menu::build(&status, Vec::new(), "", None, &[], Moving::default());
        let end = item(&on, &Action::EndMeeting);
        assert_eq!(end, ("End Meeting Mode (until 09:05)".into(), false));
        assert!(!on.actions.contains(&Action::Meeting(30)));
    }

    #[test]
    fn permission_handling_marks_the_mode() {
        for mode in [Mode::Off, Mode::AutoTools, Mode::Unattended] {
            let status = Status {
                automation: mode,
                ..Status::default()
            };
            let menu = Menu::build(&status, Vec::new(), "", None, &[], Moving::default());
            let marks: Vec<bool> = [Mode::Off, Mode::AutoTools, Mode::Unattended]
                .iter()
                .map(|m| item(&menu, &Action::Automation(*m)).1)
                .collect();
            let want: Vec<bool> = [Mode::Off, Mode::AutoTools, Mode::Unattended]
                .iter()
                .map(|m| *m == mode)
                .collect();
            assert_eq!(marks, want);
        }
    }

    #[test]
    fn bubbles_sound_and_the_pet_turn_on_and_off() {
        let status = |bubbles_hidden, muted, pet_hidden| Status {
            bubbles_hidden,
            muted,
            pet_hidden,
            ..Status::default()
        };
        let build = |s: Status| Menu::build(&s, Vec::new(), "", None, &[], Moving::default());
        let off = build(status(false, false, false));
        assert!(!item(&off, &Action::HideBubbles(true)).1);
        assert_eq!(
            item(&off, &Action::Mute(true)),
            ("Sound Effects".into(), true)
        );
        assert_eq!(item(&off, &Action::ShowPet(false)).0, "Hide Pet");
        let on = build(status(true, true, true));
        assert!(item(&on, &Action::HideBubbles(false)).1);
        assert_eq!(
            item(&on, &Action::Mute(false)),
            ("Sound Effects".into(), false)
        );
        assert_eq!(item(&on, &Action::ShowPet(true)).0, "Show Pet");
    }

    #[test]
    fn free_roam_can_be_turned_on_and_off() {
        let roams = |roams| {
            with(Moving {
                roams,
                ..Moving::default()
            })
        };
        assert!(!item(&roams(false), &Action::Roam(true)).1);
        assert!(item(&roams(true), &Action::Roam(false)).1);
    }

    #[test]
    fn size_marks_the_current_step() {
        let menu = with(Moving {
            size: 12.0,
            keep_size: true,
            ..Moving::default()
        });
        assert_eq!(
            flat(submenu(&menu, "Size")),
            [
                ("6%", false),
                ("9%", false),
                ("12%", true),
                ("15%", false),
                ("18%", false),
                ("Keep Size Across Displays", true)
            ]
        );
        assert!(menu.actions.contains(&Action::Size(6)));
        assert!(menu.actions.contains(&Action::KeepSize(false)));
    }

    #[test]
    fn displays_are_offered_outside_mini_mode() {
        let moving = |mini, displays: Vec<[f64; 2]>| Moving {
            mini,
            displays,
            on_display: 1,
            ..Moving::default()
        };
        let two = vec![[1440.0, 900.0], [2560.0, 1440.0]];
        let menu = with(moving(Some(false), two.clone()));
        assert_eq!(
            flat(submenu(&menu, "Send to Display")),
            [
                ("Display 1 (Primary)  1440×900", false),
                ("Display 2  2560×1440", true)
            ]
        );
        let titles = top(&menu.items);
        let at = titles.iter().position(|t| *t == "Send to Display").unwrap();
        assert_eq!(titles[at + 1], "Bring to Primary Display");
        assert!(menu.actions.contains(&Action::SendToDisplay(0)));

        let one = with(moving(Some(false), vec![[1440.0, 900.0]]));
        assert!(!top(&one.items).contains(&"Send to Display"));
        assert!(one.actions.contains(&Action::BringToPrimary));
        let mini = with(moving(Some(true), two));
        assert!(!top(&mini.items).contains(&"Send to Display"));
        assert!(!mini.actions.contains(&Action::BringToPrimary));
    }

    #[test]
    fn on_top_and_fullscreen() {
        let menu = |on_top, hides_in_fullscreen| {
            with(Moving {
                on_top,
                hides_in_fullscreen,
                ..Moving::default()
            })
        };
        assert!(item(&menu(true, true), &Action::HideInFullscreen(false)).1);
        assert!(
            !menu(false, true)
                .actions
                .iter()
                .any(|a| matches!(a, Action::HideInFullscreen(_)))
        );
        assert!(item(&menu(true, false), &Action::OnTop(false)).1);
    }

    #[test]
    fn colors_only_for_themes_that_allow_them() {
        use theme::Tint;
        let menu = with(Moving {
            tint: Some(Tint::Gold),
            ..Moving::default()
        });
        assert_eq!(
            flat(submenu(&menu, "Color")),
            [
                ("Default", false),
                ("Midnight", false),
                ("Gold", true),
                ("Vaporwave", false),
                ("Matcha", false),
                ("Monochrome", false)
            ]
        );
        assert!(!top(&with(Moving::default()).items).contains(&"Color"));
    }

    #[test]
    fn every_accessory_has_its_words() {
        for one in [wardrobe(true), wardrobe(false)].concat() {
            for lang in [ui::Lang::English, ui::Lang::Portuguese] {
                assert!(ui::text(lang, accessory_words(one)).is_some(), "{one:?}");
            }
        }
    }

    #[test]
    fn accessories_only_for_themes_with_a_place_for_them() {
        use theme::{Accessory, Worn};
        let menu = with(Moving {
            wardrobe: Wardrobe {
                hats: true,
                mouth: true,
                worn: Worn {
                    head: Some(Accessory::Halo),
                    mouth: Some(Accessory::Cigarette),
                },
                holidays: true,
            },
            ..Moving::default()
        });
        let items = flat(submenu(&menu, "Accessories"));
        assert_eq!(items.len(), 11);
        assert_eq!(items[0], ("None", false));
        assert_eq!(
            items[8..],
            [
                ("Halo", true),
                ("Cigarette", true),
                ("Holiday auto outfit", true)
            ]
        );
        // Chosen again, it comes off.
        assert!(item(&menu, &Action::Wear(false, None)).1);
        assert!(item(&menu, &Action::HolidayHats(false)).1);
        assert!(!top(&with(Moving::default()).items).contains(&"Accessories"));
    }

    #[test]
    fn gravity_turns_on_and_off() {
        let gravity = |gravity| {
            with(Moving {
                gravity,
                ..Moving::default()
            })
        };
        assert!(!item(&gravity(false), &Action::Gravity(true)).1);
        assert!(item(&gravity(true), &Action::Gravity(false)).1);
    }

    #[test]
    fn throws_across_only_with_gravity_and_more_displays() {
        let menu = |gravity, displays: usize, throws_across| {
            with(Moving {
                gravity,
                throws_across,
                displays: vec![[1920.0, 1080.0]; displays],
                ..Moving::default()
            })
        };
        assert!(!item(&menu(true, 2, false), &Action::ThrowAcross(true)).1);
        assert!(item(&menu(true, 2, true), &Action::ThrowAcross(false)).1);
        for (gravity, displays) in [(false, 2), (true, 1)] {
            let menu = menu(gravity, displays, true);
            let offered = |a: &Action| matches!(a, Action::ThrowAcross(_));
            assert!(!menu.actions.iter().any(offered));
        }
    }

    #[test]
    fn roam_area_items_only_when_they_can_be_used() {
        let menu = |can_choose_area, has_area| {
            with(Moving {
                can_choose_area,
                has_area,
                ..Moving::default()
            })
            .actions
        };
        let has = |actions: Vec<Action>, action| actions.contains(&action);
        assert!(!has(menu(false, false), Action::ChooseArea));
        assert!(!has(menu(false, false), Action::RemoveArea));
        assert!(has(menu(true, false), Action::ChooseArea));
        assert!(has(menu(true, true), Action::RemoveArea));
        // A pet too large for the display can still remove an area chosen before.
        assert!(has(menu(false, true), Action::RemoveArea));
    }

    #[test]
    fn mini_mode_only_with_a_theme_that_has_it() {
        let mini = |mini| {
            with(Moving {
                mini,
                ..Moving::default()
            })
        };
        assert!(
            !mini(None)
                .actions
                .iter()
                .any(|a| matches!(a, Action::Mini(_)))
        );
        assert!(mini(Some(false)).actions.contains(&Action::Mini(true)));
        assert!(item(&mini(Some(true)), &Action::Mini(false)).1);
    }

    #[test]
    fn hooks_can_be_installed_repaired_and_removed() {
        use Action::{ExplainHooks, InstallHooks, RemoveHooks};
        let actions = |status: Option<HookStatus>| {
            let actions = menu(false, status.as_ref()).actions;
            // Between *Open Themes Folder* and *Open Dashboard*.
            let folder = (actions.iter())
                .position(|action| *action == Action::OpenThemesFolder)
                .expect("the themes folder");
            // The other tools' submenu follows: only *Doctor* without tools.
            let rest = &actions[folder + 1..actions.len() - 4];
            assert_eq!(rest.last(), Some(&Action::Doctor));
            rest[..rest.len() - 1].to_vec()
        };
        assert_eq!(actions(None), []);
        assert_eq!(actions(Some(HookStatus::Missing)), [InstallHooks]);
        assert_eq!(
            actions(Some(HookStatus::Partial)),
            [InstallHooks, RemoveHooks]
        );
        assert_eq!(actions(Some(HookStatus::Installed)), [RemoveHooks]);
        assert_eq!(
            actions(Some(HookStatus::Unreadable("x".into()))),
            [ExplainHooks]
        );
    }

    #[test]
    fn sleep_becomes_wake() {
        assert_eq!(menu(false, None).actions[0], Action::Sleep);
        assert_eq!(menu(true, None).actions[0], Action::Wake);
    }

    #[test]
    fn no_line_twice_or_first() {
        let menu = menu(false, None);
        assert!(!matches!(menu.items.first(), Some(MenuItem::Separator)));
        let lines = menu.items.windows(2);
        assert!(
            lines
                .into_iter()
                .all(|pair| pair != [MenuItem::Separator, MenuItem::Separator])
        );
    }

    #[test]
    fn menu_marks_the_current_theme() {
        let theme = |id: &str, problem: Option<&str>| Listed {
            id: id.into(),
            name: id.to_uppercase(),
            problem: problem.map(String::from),
        };
        let themes = vec![theme("a", None), theme("b", None), theme("c", Some("x"))];
        let menu = Menu::new(false, true, themes, "b", None, Moving::default());
        assert_eq!(
            flat(submenu(&menu, "Theme")),
            [
                ("A", false),
                ("B", true),
                ("C: Problem…", false),
                ("Import Theme…", false),
                ("Open Themes Folder", false)
            ]
        );
        assert!(menu.actions.contains(&Action::ExplainTheme("c".into())));
        assert_eq!(menu.actions.last(), Some(&Action::Quit));
    }
}

#[cfg(test)]
mod tool_tests {
    use super::*;

    #[test]
    fn each_agent_on_this_mac_can_be_connected_repaired_or_removed() {
        let tool = |id, name, status| Tool { id, name, status };
        let tools = [
            tool("gemini-cli", "Gemini CLI", ToolStatus::Missing),
            tool("codex", "Codex CLI", ToolStatus::Partial),
            tool("pi", "Pi", ToolStatus::Installed),
            tool("qoder", "Qoder", ToolStatus::Unreadable("x".into())),
        ];
        let menu = Menu::build(
            &Status::default(),
            Vec::new(),
            "",
            None,
            &tools,
            Moving::default(),
        );
        let has = |action: Action| menu.actions.contains(&action);
        assert!(has(Action::Connect("gemini-cli".into())));
        assert!(!has(Action::Disconnect("gemini-cli".into())));
        assert!(has(Action::Connect("codex".into())));
        assert!(has(Action::Disconnect("codex".into())));
        assert!(has(Action::Disconnect("pi".into())));
        assert!(!has(Action::Connect("pi".into())));
        assert!(has(Action::ExplainTool("qoder".into())));
        assert!(has(Action::Doctor));
        // Nothing is offered for an agent that is not here.
        let none = Menu::build(
            &Status::default(),
            Vec::new(),
            "",
            None,
            &[],
            Moving::default(),
        );
        assert!(none.actions.contains(&Action::Doctor));
        assert!(!none.actions.iter().any(|a| matches!(a, Action::Connect(_))));
    }
}
