use agents::claude::HookStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Sleep,
    Wake,
    InstallHooks,
    RemoveHooks,
    ExplainHooks,
    Quit,
}

/// `hooks` is `None` until they were checked.
pub fn items(asleep: bool, hooks: Option<&HookStatus>) -> Vec<(&'static str, Action)> {
    let mut items = vec![if asleep {
        ("Wake", Action::Wake)
    } else {
        ("Sleep (Do Not Disturb)", Action::Sleep)
    }];
    let install = |title| (title, Action::InstallHooks);
    let remove = ("Remove Claude Code Hooks", Action::RemoveHooks);
    match hooks {
        None => {}
        Some(HookStatus::Missing) => items.push(install("Install Claude Code Hooks")),
        Some(HookStatus::Partial) => {
            items.extend([install("Repair Claude Code Hooks"), remove]);
        }
        Some(HookStatus::Installed) => items.push(remove),
        Some(HookStatus::Unreadable(_)) => {
            items.push(("Claude Code Hooks: Problem…", Action::ExplainHooks));
        }
    }
    items.push(("Quit", Action::Quit));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_can_be_installed_repaired_and_removed() {
        use Action::{ExplainHooks, InstallHooks, RemoveHooks};
        let actions = |status: Option<HookStatus>| {
            let items = items(false, status.as_ref());
            let middle = &items[1..items.len() - 1];
            middle.iter().map(|(_, action)| *action).collect::<Vec<_>>()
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
        assert_eq!(items(false, None)[0].1, Action::Sleep);
        assert_eq!(items(true, None)[0].1, Action::Wake);
    }
}
