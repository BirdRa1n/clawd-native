//! Finds what the Claude Code hooks need and installs them.

use agents::claude::{self, Hook, HookStatus};
use agents::{node, search_folders};
use std::io;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Places {
    pub home: PathBuf,
    /// Where Claude Code keeps its settings.
    pub claude: PathBuf,
}

impl Places {
    /// Where this app keeps what is its own.
    pub fn own(&self) -> PathBuf {
        self.home.join(".clawd-native")
    }

    pub fn new(home: PathBuf) -> Self {
        let claude = std::env::var_os("CLAUDE_CONFIG_DIR");
        Self {
            claude: claude.map_or_else(|| home.join(".claude"), PathBuf::from),
            home,
        }
    }

    /// The hook as it should be installed now, or `None` without a usable Node.js. Slow, as it
    /// runs other programs. `starts`: a session that starts opens the app.
    fn find_hook(&self, starts: bool) -> Option<Hook> {
        let folders = search_folders(&self.home);
        Some(Hook {
            node: node::find(&self.home, &folders)?,
            script: claude::script_path(&self.home),
            version: claude::find_version(&self.home, &folders),
            start: starts.then(std::env::current_exe).and_then(Result::ok),
        })
    }

    /// Quick. Without Node.js, installed hooks count as broken.
    pub fn status(&self, hook: Option<&Hook>) -> HookStatus {
        let without_node = Hook {
            node: PathBuf::new(),
            script: PathBuf::new(),
            version: None,
            start: None,
        };
        claude::status(&self.claude, hook.unwrap_or(&without_node))
    }

    /// Finds the hook and, if the user had installed it, brings our script up to date. Never
    /// changes Claude Code's settings. Slow.
    pub fn check(&self, starts: bool) -> Option<Hook> {
        if let Err(error) = claude::refresh_status_line(&self.claude, &self.home) {
            eprintln!("clawd-native: status line: {error}");
        }
        let hook = self.find_hook(starts);
        let status = self.status(hook.as_ref());
        if matches!(status, HookStatus::Partial | HookStatus::Installed)
            && let Err(error) = claude::write_script(&self.home)
        {
            eprintln!("{error}");
        }
        hook
    }

    /// Slow.
    pub fn install(&self, starts: bool) -> io::Result<Hook> {
        let hook = self.find_hook(starts).ok_or_else(|| {
            io::Error::other("Node.js 18 or later was not found on this computer.")
        })?;
        claude::write_script(&self.home)?;
        claude::install(&self.claude, &hook)?;
        Ok(hook)
    }

    /// Claude Code's status line, which tells the limits. Slow.
    pub fn install_status_line(&self) -> io::Result<()> {
        let node = node::find(&self.home, &search_folders(&self.home)).ok_or_else(|| {
            io::Error::other("Node.js 18 or later was not found on this computer.")
        })?;
        claude::install_status_line(&self.claude, &self.home, &node)
    }

    /// As `install`, but only where the user had installed it: `None` when they had not. Slow.
    pub fn repair(&self, starts: bool) -> io::Result<Option<Hook>> {
        match self.status(None) {
            HookStatus::Missing => Ok(None),
            HookStatus::Unreadable(reason) => Err(io::Error::other(reason)),
            HookStatus::Partial | HookStatus::Installed => self.install(starts).map(Some),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_on_request_and_repairs_the_script() {
        let home = std::env::temp_dir().join(format!("clawd-hooks-{}", std::process::id()));
        let places = Places {
            claude: home.join(".claude"),
            home: home.clone(),
        };
        std::fs::create_dir_all(&places.claude).unwrap();
        let hook = places.check(false).expect("Node.js");
        assert_eq!(places.status(Some(&hook)), HookStatus::Missing);
        assert!(!hook.script.exists(), "nothing without a click");

        assert!(places.repair(true).unwrap().is_none(), "nor a repair");
        assert_eq!(places.status(Some(&hook)), HookStatus::Missing);

        let hook = places.install(false).unwrap();
        assert_eq!(places.status(Some(&hook)), HookStatus::Installed);
        assert_eq!(places.status(None), HookStatus::Partial, "Node.js is gone");
        std::fs::write(&hook.script, "old").unwrap();
        places.check(false);
        let script = std::fs::read_to_string(&hook.script).unwrap();
        assert!(script.contains("SessionStart"));
        let opens = places.repair(true).unwrap().expect("it was installed");
        assert!(opens.start.is_some());
        assert_eq!(places.status(Some(&opens)), HookStatus::Installed);
        assert_eq!(places.status(Some(&hook)), HookStatus::Partial);
        std::fs::remove_dir_all(home).unwrap();
    }
}
