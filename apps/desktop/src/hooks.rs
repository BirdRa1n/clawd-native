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
    pub fn new(home: PathBuf) -> Self {
        let claude = std::env::var_os("CLAUDE_CONFIG_DIR");
        Self {
            claude: claude.map_or_else(|| home.join(".claude"), PathBuf::from),
            home,
        }
    }

    /// The hook as it should be installed now, or `None` without a usable Node.js. Slow, as it
    /// runs other programs.
    fn find_hook(&self) -> Option<Hook> {
        let folders = search_folders(&self.home);
        Some(Hook {
            node: node::find(&self.home, &folders)?,
            script: claude::script_path(&self.home),
            version: claude::find_version(&self.home, &folders),
        })
    }

    /// Quick. Without Node.js, installed hooks count as broken.
    pub fn status(&self, hook: Option<&Hook>) -> HookStatus {
        let without_node = Hook {
            node: PathBuf::new(),
            script: PathBuf::new(),
            version: None,
        };
        claude::status(&self.claude, hook.unwrap_or(&without_node))
    }

    /// Finds the hook and, if the user had installed it, brings our script up to date. Never
    /// changes Claude Code's settings. Slow.
    pub fn check(&self) -> Option<Hook> {
        let hook = self.find_hook();
        let status = self.status(hook.as_ref());
        if matches!(status, HookStatus::Partial | HookStatus::Installed)
            && let Err(error) = claude::write_script(&self.home)
        {
            eprintln!("{error}");
        }
        hook
    }

    /// Slow.
    pub fn install(&self) -> io::Result<Hook> {
        let hook = self
            .find_hook()
            .ok_or_else(|| io::Error::other("Node.js 18 or later was not found on this Mac."))?;
        claude::write_script(&self.home)?;
        claude::install(&self.claude, &hook)?;
        Ok(hook)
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
        let hook = places.check().expect("Node.js");
        assert_eq!(places.status(Some(&hook)), HookStatus::Missing);
        assert!(!hook.script.exists(), "nothing without a click");

        let hook = places.install().unwrap();
        assert_eq!(places.status(Some(&hook)), HookStatus::Installed);
        assert_eq!(places.status(None), HookStatus::Partial, "Node.js is gone");
        std::fs::write(&hook.script, "old").unwrap();
        places.check();
        let script = std::fs::read_to_string(&hook.script).unwrap();
        assert!(script.contains("SessionStart"));
        std::fs::remove_dir_all(home).unwrap();
    }
}
