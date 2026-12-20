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
    RemoveArea,
    UseTheme(String),
    ExplainTheme(String),
    OpenThemesFolder,
    InstallHooks,
    RemoveHooks,
    ExplainHooks,
    Quit,
}

/// The items that move the pet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moving {
    /// `None` when the theme has no mini mode.
    pub mini: Option<bool>,
    pub roams: bool,
    pub gravity: bool,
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
        menu.add_checked("Mute Sounds", muted, Action::Mute(!muted));
        menu.add_submenu("Theme", Self::themes(themes, current));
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

    fn themes(themes: Vec<Listed>, current: &str) -> Self {
        let mut menu = Self::default();
        for Listed { id, name, problem } in themes {
            if problem.is_some() {
                menu.add(&format!("{name}: Problem…"), Action::ExplainTheme(id));
                continue;
            }
            menu.add_checked(&name, id == current, Action::UseTheme(id));
        }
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
            actions[5..actions.len() - 1].to_vec()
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
            assert_eq!(menu.items[3], MenuItem::Action { title, checked });
            assert_eq!(menu.actions[3], Action::Mute(!muted));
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
        let MenuItem::Submenu { items, .. } = &menu.items[4] else {
            panic!("a submenu");
        };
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
                ("Open Themes Folder", false)
            ]
        );
        assert_eq!(
            menu.actions,
            [
                Action::Sleep,
                Action::Roam(true),
                Action::Gravity(true),
                Action::Mute(false),
                Action::UseTheme("a".into()),
                Action::UseTheme("b".into()),
                Action::ExplainTheme("c".into()),
                Action::OpenThemesFolder,
                Action::Quit
            ]
        );
    }
}
