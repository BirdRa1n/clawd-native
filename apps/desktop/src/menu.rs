use agents::claude::HookStatus;
use platform::MenuItem;
use theme::Listed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Sleep,
    Wake,
    UseTheme(String),
    ExplainTheme(String),
    OpenThemesFolder,
    InstallHooks,
    RemoveHooks,
    ExplainHooks,
    Quit,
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
        themes: Vec<Listed>,
        current: &str,
        hooks: Option<&HookStatus>,
    ) -> Self {
        let mut menu = Self::default();
        if asleep {
            menu.add("Wake", Action::Wake);
        } else {
            menu.add("Sleep (Do Not Disturb)", Action::Sleep);
        }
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
            menu.items.push(MenuItem::Action {
                title: name,
                checked: id == current,
            });
            menu.actions.push(Action::UseTheme(id));
        }
        menu.add("Open Themes Folder", Action::OpenThemesFolder);
        menu
    }

    fn add(&mut self, title: &str, action: Action) {
        self.items.push(title.into());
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
        Menu::new(asleep, Vec::new(), "", hooks)
    }

    #[test]
    fn hooks_can_be_installed_repaired_and_removed() {
        use Action::{ExplainHooks, InstallHooks, RemoveHooks};
        let actions = |status: Option<HookStatus>| {
            let actions = menu(false, status.as_ref()).actions;
            // Between *Open Themes Folder* and *Quit*.
            actions[2..actions.len() - 1].to_vec()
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
    fn menu_marks_the_current_theme() {
        let theme = |id: &str, problem: Option<&str>| Listed {
            id: id.into(),
            name: id.to_uppercase(),
            problem: problem.map(String::from),
        };
        let themes = vec![theme("a", None), theme("b", None), theme("c", Some("x"))];
        let menu = Menu::new(false, themes, "b", None);
        let MenuItem::Submenu { items, .. } = &menu.items[1] else {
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
                Action::UseTheme("a".into()),
                Action::UseTheme("b".into()),
                Action::ExplainTheme("c".into()),
                Action::OpenThemesFolder,
                Action::Quit
            ]
        );
    }
}
