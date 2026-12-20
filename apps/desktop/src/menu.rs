use agents::claude::HookStatus;
use platform::MenuItem;
use theme::Listed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Sleep,
    Wake,
    Mute(bool),
    /// Enter, or leave.
    Mini(bool),
    /// Turn free roam on, or off.
    Roam(bool),
    ChooseArea,
    /// Turn gravity on, or off.
    Gravity(bool),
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
    Quit,
}

/// The items that move the pet.
#[derive(Clone, Debug, Default)]
pub struct Moving {
    /// `None` when the theme has no mini mode.
    pub mini: Option<bool>,
    pub roams: bool,
    pub gravity: bool,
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
    /// The shown theme's variants, the default first.
    pub variants: Vec<theme::Variant>,
    pub variant: String,
    /// `None` when the theme has no dark drawings.
    pub appearance: Option<theme::Appearance>,
    /// The pet fits in the work area.
    pub can_choose_area: bool,
    pub has_area: bool,
}

#[derive(Default)]
pub struct Menu {
    pub items: Vec<MenuItem>,
    /// In the order in which `MenuItem` counts them.
    pub actions: Vec<Action>,
}

impl Menu {
    /// `hooks` is `None` until they were checked.
    pub fn new(
        asleep: bool,
        muted: bool,
        themes: Vec<Listed>,
        current: &str,
        hooks: Option<&HookStatus>,
        moving: Moving,
    ) -> Self {
        let mut menu = Self::default();
        if asleep {
            menu.add("Wake", Action::Wake);
        } else {
            menu.add("Sleep (Do Not Disturb)", Action::Sleep);
        }
        if let Some(on) = moving.mini {
            menu.add_checked("Mini Mode", on, Action::Mini(!on));
        }
        let roams = moving.roams;
        menu.add_checked("Free Roam", roams, Action::Roam(!roams));
        if moving.can_choose_area {
            menu.add("Choose Roam Area…", Action::ChooseArea);
        }
        if moving.has_area {
            menu.add("Remove Roam Area", Action::RemoveArea);
        }
        let falls = moving.gravity;
        menu.add_checked("Gravity", falls, Action::Gravity(!falls));
        menu.add_submenu("Size", Self::sizes(moving.size, moving.keep_size));
        if let Some(current) = moving.tint {
            let mut tints = Self::default();
            for tint in theme::Tint::ALL {
                tints.add_checked(tint.label(), tint == current, Action::Tint(tint));
            }
            menu.add_submenu("Color", tints);
        }
        // Mini mode keeps the pet on its edge.
        if moving.mini != Some(true) {
            if moving.displays.len() > 1 {
                let displays = Self::displays(&moving.displays, moving.on_display);
                menu.add_submenu("Send to Display", displays);
            }
            menu.add("Bring to Primary Display", Action::BringToPrimary);
        }
        let on_top = moving.on_top;
        menu.add_checked("Always on Top", on_top, Action::OnTop(!on_top));
        // Below other windows, it hides in fullscreen anyway.
        if on_top {
            let hides = moving.hides_in_fullscreen;
            menu.add_checked(
                "Hide in Fullscreen",
                hides,
                Action::HideInFullscreen(!hides),
            );
        }
        menu.add_checked("Mute Sounds", muted, Action::Mute(!muted));
        menu.add_submenu("Theme", Self::themes(themes, current, &moving));
        match hooks {
            None => {}
            Some(HookStatus::Missing) => {
                menu.add("Install Claude Code Hooks", Action::InstallHooks);
            }
            Some(HookStatus::Partial) => {
                menu.add("Repair Claude Code Hooks", Action::InstallHooks);
                menu.add("Remove Claude Code Hooks", Action::RemoveHooks);
            }
            Some(HookStatus::Installed) => {
                menu.add("Remove Claude Code Hooks", Action::RemoveHooks);
            }
            Some(HookStatus::Unreadable(_)) => {
                menu.add("Claude Code Hooks: Problem…", Action::ExplainHooks);
            }
        }
        menu.add("Quit", Action::Quit);
        menu
    }

    fn displays(sizes: &[[f64; 2]], on: usize) -> Self {
        let mut menu = Self::default();
        for (at, [w, h]) in sizes.iter().enumerate() {
            let n = at + 1;
            let name = if at == 0 {
                format!("Display {n} (Primary)")
            } else {
                format!("Display {n}")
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

    fn sizes(size: f64, keep: bool) -> Self {
        let mut menu = Self::default();
        for step in platform::SIZE_STEPS {
            // Whole steps, so they fit in the action.
            let percent = step as u8;
            menu.add_checked(&format!("{percent}%"), size == step, Action::Size(percent));
        }
        menu.add_checked("Keep Size Across Displays", keep, Action::KeepSize(!keep));
        menu
    }

    fn themes(themes: Vec<Listed>, current: &str, moving: &Moving) -> Self {
        let mut menu = Self::default();
        for Listed { id, name, problem } in themes {
            if problem.is_some() {
                menu.add(&format!("{name}: Problem…"), Action::ExplainTheme(id));
                continue;
            }
            menu.add_checked(&name, id == current, Action::UseTheme(id));
        }
        if moving.variants.len() > 1 {
            let mut variants = Self::default();
            for theme::Variant { id, name } in &moving.variants {
                let action = Action::Variant(id.clone());
                variants.add_checked(name, *id == moving.variant, action);
            }
            menu.add_submenu("Variant", variants);
        }
        if let Some(current) = moving.appearance {
            let mut looks = Self::default();
            for look in theme::Appearance::ALL {
                looks.add_checked(look.label(), look == current, Action::Appearance(look));
            }
            menu.add_submenu("Appearance", looks);
        }
        menu.add("Import Theme…", Action::ImportTheme);
        menu.add("Open Themes Folder", Action::OpenThemesFolder);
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

    fn add_submenu(&mut self, title: &str, menu: Self) {
        self.items.push(MenuItem::Submenu {
            title: title.to_string(),
            items: menu.items,
        });
        self.actions.extend(menu.actions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(asleep: bool, hooks: Option<&HookStatus>) -> Menu {
        Menu::new(asleep, false, Vec::new(), "", hooks, Moving::default())
    }

    #[test]
    fn free_roam_can_be_turned_on_and_off() {
        let menu = |roams| {
            let moving = Moving {
                roams,
                ..Moving::default()
            };
            Menu::new(false, false, Vec::new(), "", None, moving)
        };
        let checked = |menu: &Menu, action| {
            let index = menu
                .actions
                .iter()
                .position(|a| *a == action)
                .expect("the item");
            match &menu.items[index] {
                MenuItem::Action { checked, .. } => *checked,
                MenuItem::Submenu { .. } => panic!("not an item"),
            }
        };
        assert!(!checked(&menu(false), Action::Roam(true)));
        assert!(checked(&menu(true), Action::Roam(false)));
    }

    #[test]
    fn size_marks_the_current_step() {
        let moving = Moving {
            size: 12.0,
            keep_size: true,
            ..Moving::default()
        };
        let menu = Menu::new(false, false, Vec::new(), "", None, moving);
        let at = (menu.items.iter())
            .position(|item| matches!(item, MenuItem::Submenu { title, .. } if title == "Size"));
        let Some(MenuItem::Submenu { items, .. }) = at.map(|at| &menu.items[at]) else {
            panic!("a Size submenu");
        };
        let shown: Vec<_> = (items.iter())
            .map(|item| match item {
                MenuItem::Action { title, checked } => (title.as_str(), *checked),
                MenuItem::Submenu { .. } => panic!("no deeper menu"),
            })
            .collect();
        assert_eq!(
            shown,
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

    fn titles(items: &[MenuItem]) -> Vec<(&str, bool)> {
        (items.iter())
            .map(|item| match item {
                MenuItem::Action { title, checked } => (title.as_str(), *checked),
                MenuItem::Submenu { title, .. } => (title.as_str(), false),
            })
            .collect()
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
        let menu = Menu::new(
            false,
            false,
            Vec::new(),
            "",
            None,
            moving(Some(false), two.clone()),
        );
        let at = (menu.items.iter())
            .position(|item| matches!(item, MenuItem::Submenu { title, .. } if title == "Send to Display"))
            .expect("a Send to Display submenu");
        let MenuItem::Submenu { items, .. } = &menu.items[at] else {
            unreachable!()
        };
        assert_eq!(
            titles(items),
            [
                ("Display 1 (Primary)  1440×900", false),
                ("Display 2  2560×1440", true)
            ]
        );
        assert_eq!(
            titles(&menu.items)[at + 1],
            ("Bring to Primary Display", false)
        );
        assert!(menu.actions.contains(&Action::SendToDisplay(0)));
        assert!(menu.actions.contains(&Action::BringToPrimary));

        // One display: only the way back.
        let one = Menu::new(
            false,
            false,
            Vec::new(),
            "",
            None,
            moving(None, vec![[1440.0, 900.0]]),
        );
        let shown = titles(&one.items);
        assert!(!shown.contains(&("Send to Display", false)));
        assert!(shown.contains(&("Bring to Primary Display", false)));

        // In mini mode, neither.
        let mini = Menu::new(false, false, Vec::new(), "", None, moving(Some(true), two));
        let shown = titles(&mini.items);
        assert!(!shown.contains(&("Send to Display", false)));
        assert!(!shown.contains(&("Bring to Primary Display", false)));
    }

    #[test]
    fn hide_in_fullscreen_only_while_on_top() {
        let moving = |on_top| Moving {
            on_top,
            hides_in_fullscreen: true,
            ..Moving::default()
        };
        let menu = Menu::new(false, false, Vec::new(), "", None, moving(true));
        let shown = titles(&menu.items);
        assert!(shown.contains(&("Always on Top", true)));
        assert!(shown.contains(&("Hide in Fullscreen", true)));
        assert!(menu.actions.contains(&Action::OnTop(false)));
        assert!(menu.actions.contains(&Action::HideInFullscreen(false)));

        let menu = Menu::new(false, false, Vec::new(), "", None, moving(false));
        let shown = titles(&menu.items);
        assert!(shown.contains(&("Always on Top", false)));
        assert!(
            !shown
                .iter()
                .any(|(title, _)| *title == "Hide in Fullscreen")
        );
        assert!(menu.actions.contains(&Action::OnTop(true)));
    }

    fn submenu<'a>(items: &'a [MenuItem], name: &str) -> Option<&'a [MenuItem]> {
        items.iter().find_map(|item| match item {
            MenuItem::Submenu { title, items } if title == name => Some(&items[..]),
            _ => None,
        })
    }

    #[test]
    fn variants_appearance_and_import_under_theme() {
        use theme::{Appearance, Variant};
        let variant = |id: &str, name: &str| Variant {
            id: id.into(),
            name: name.into(),
        };
        let moving = Moving {
            variants: vec![variant("default", "Plain"), variant("slow", "Slow")],
            variant: "slow".into(),
            appearance: Some(Appearance::Dark),
            ..Moving::default()
        };
        let menu = Menu::new(false, false, Vec::new(), "", None, moving);
        let theme = submenu(&menu.items, "Theme").expect("a Theme submenu");
        let variants = submenu(theme, "Variant").expect("a Variant submenu");
        assert_eq!(titles(variants), [("Plain", false), ("Slow", true)]);
        let looks = submenu(theme, "Appearance").expect("an Appearance submenu");
        assert_eq!(
            titles(looks),
            [("Follow System", false), ("Light", false), ("Dark", true)]
        );
        assert!(titles(theme).contains(&("Import Theme…", false)));
        for action in [
            Action::Variant("default".into()),
            Action::Appearance(Appearance::System),
            Action::ImportTheme,
        ] {
            assert!(menu.actions.contains(&action), "{action:?}");
        }
        // One variant and no dark look: nothing to choose.
        let plain = Moving {
            variants: vec![variant("default", "Plain")],
            ..Moving::default()
        };
        let menu = Menu::new(false, false, Vec::new(), "", None, plain);
        let theme = submenu(&menu.items, "Theme").unwrap();
        assert!(submenu(theme, "Variant").is_none() && submenu(theme, "Appearance").is_none());
    }

    #[test]
    fn colors_only_for_themes_that_allow_them() {
        use theme::Tint;
        let with = |tint| Moving {
            tint,
            ..Moving::default()
        };
        let menu = Menu::new(false, false, Vec::new(), "", None, with(Some(Tint::Gold)));
        let colors = (menu.items.iter()).find_map(|item| match item {
            MenuItem::Submenu { title, items } if title == "Color" => Some(items),
            _ => None,
        });
        assert_eq!(
            titles(colors.expect("a Color submenu")),
            [
                ("Default", false),
                ("Midnight", false),
                ("Gold", true),
                ("Vaporwave", false),
                ("Matcha", false),
                ("Monochrome", false)
            ]
        );
        assert!(menu.actions.contains(&Action::Tint(Tint::None)));
        let menu = Menu::new(false, false, Vec::new(), "", None, with(None));
        assert!(!titles(&menu.items).contains(&("Color", false)));
    }

    #[test]
    fn gravity_turns_on_and_off() {
        let menu = |gravity| {
            let moving = Moving {
                gravity,
                ..Moving::default()
            };
            Menu::new(false, false, Vec::new(), "", None, moving)
        };
        let off = menu(false);
        let at = off.actions.iter().position(|a| *a == Action::Gravity(true));
        let at = at.expect("the item");
        assert!(matches!(
            off.items[at],
            MenuItem::Action { checked: false, .. }
        ));
        let on = menu(true);
        assert_eq!(on.actions[at], Action::Gravity(false));
        assert!(matches!(
            on.items[at],
            MenuItem::Action { checked: true, .. }
        ));
    }

    #[test]
    fn roam_area_items_only_when_they_can_be_used() {
        let menu = |can_choose_area, has_area| {
            let moving = Moving {
                can_choose_area,
                has_area,
                ..Moving::default()
            };
            Menu::new(false, false, Vec::new(), "", None, moving).actions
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
        let with = |mini| {
            let moving = Moving {
                mini,
                ..Moving::default()
            };
            Menu::new(false, false, Vec::new(), "", None, moving)
        };
        assert!(!with(None).actions.contains(&Action::Mini(true)));
        assert!(!with(None).actions.contains(&Action::Mini(false)));
        let off = with(Some(false));
        assert!(off.actions.contains(&Action::Mini(true)));
        let on = with(Some(true));
        let index = on.actions.iter().position(|a| *a == Action::Mini(false));
        let checked = |items: &[MenuItem], index| match &items[index] {
            MenuItem::Action { checked, .. } => *checked,
            MenuItem::Submenu { .. } => false,
        };
        assert!(checked(&on.items, index.expect("an item to leave")));
    }

    #[test]
    fn hooks_can_be_installed_repaired_and_removed() {
        use Action::{ExplainHooks, InstallHooks, RemoveHooks};
        let actions = |status: Option<HookStatus>| {
            let actions = menu(false, status.as_ref()).actions;
            // Between *Open Themes Folder* and *Quit*.
            let folder = (actions.iter())
                .position(|action| *action == Action::OpenThemesFolder)
                .expect("the themes folder");
            actions[folder + 1..actions.len() - 1].to_vec()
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
    fn mute_has_a_mark() {
        for muted in [false, true] {
            let menu = Menu::new(false, muted, Vec::new(), "", None, Moving::default());
            let title = "Mute Sounds".to_string();
            let checked = muted;
            assert!(menu.items.contains(&MenuItem::Action { title, checked }));
            assert!(menu.actions.contains(&Action::Mute(!muted)));
        }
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
        let themes = (menu.items.iter()).find_map(|item| match item {
            MenuItem::Submenu { title, items } if title == "Theme" => Some(items),
            _ => None,
        });
        let items = themes.expect("a Theme submenu");
        let shown: Vec<_> = (items.iter())
            .map(|item| match item {
                MenuItem::Action { title, checked } => (title.as_str(), *checked),
                MenuItem::Submenu { .. } => panic!("no submenu"),
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("A", false),
                ("B", true),
                ("C: Problem…", false),
                ("Import Theme…", false),
                ("Open Themes Folder", false)
            ]
        );
        assert_eq!(
            menu.actions,
            [
                Action::Sleep,
                Action::Roam(true),
                Action::Gravity(true),
                Action::Size(6),
                Action::Size(9),
                Action::Size(12),
                Action::Size(15),
                Action::Size(18),
                Action::KeepSize(true),
                Action::BringToPrimary,
                Action::OnTop(true),
                Action::Mute(false),
                Action::UseTheme("a".into()),
                Action::UseTheme("b".into()),
                Action::ExplainTheme("c".into()),
                Action::ImportTheme,
                Action::OpenThemesFolder,
                Action::Quit
            ]
        );
    }
}
