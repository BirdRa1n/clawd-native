//! Hooks kept as TOML arrays of tables, one table per event (Kimi CLI's `[[hooks]]`, CodeWhale's
//! `[[hooks.hooks]]`). Edited as text, so the user's comments and order stay as they were.

use crate::file::Config;
use crate::install::{Command, SCRIPT_NAME, Status};
use std::fs;
use std::io;

pub struct Layout {
    /// Such as `[[hooks]]`.
    header: &'static str,
    /// A table that must exist before our entries, and what it holds when we make it.
    table: Option<(&'static str, &'static str)>,
    /// Our tables, without their header.
    tables: fn(&Command) -> Vec<String>,
}

fn quoted(text: &str) -> String {
    // A JSON string is a TOML basic string.
    serde_json::to_string(text).unwrap_or_default()
}

const KIMI_EVENTS: [&str; 13] = [
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "Stop",
    "StopFailure",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
    "Notification",
];

/// Kimi Code drops every hook of the file for one key it does not know, so only these.
fn kimi_table(cmd: &Command, event: &str) -> String {
    let command = quoted(&cmd.shell(event));
    format!("event = \"{event}\"\ncommand = {command}\nmatcher = \"\"\ntimeout = 30\n")
}

/// The first Kimi CLI.
pub const KIMI: Layout = Layout {
    header: "[[hooks]]",
    table: None,
    tables: |cmd| {
        let events = KIMI_EVENTS.iter();
        events.map(|event| kimi_table(cmd, event)).collect()
    },
};

/// Its successor, Kimi Code, which also tells when it asks for permission.
pub const KIMI_CODE: Layout = Layout {
    header: "[[hooks]]",
    table: None,
    tables: |cmd| {
        let more = ["PermissionRequest", "PermissionResult", "Interrupt"];
        let events = KIMI_EVENTS.iter().chain(&more);
        events.map(|event| kimi_table(cmd, event)).collect()
    },
};

pub const CODEWHALE: Layout = Layout {
    header: "[[hooks.hooks]]",
    table: Some(("[hooks]", "enabled = true\n")),
    tables: |cmd| {
        let events = [
            "session_start",
            "session_end",
            "message_submit",
            "tool_call_before",
            "tool_call_after",
            "mode_change",
            "on_error",
        ];
        events
            .into_iter()
            .map(|event| {
                let command = quoted(&cmd.shell(event));
                let tail = if event == "session_end" {
                    "timeout_secs = 30\ncontinue_on_error = true\n"
                } else {
                    "background = true\ntimeout_secs = 5\n"
                };
                format!(
                    "# managed by clawd-native\nevent = \"{event}\"\ncommand = {command}\n{tail}"
                )
            })
            .collect()
    },
};

/// A table header, as written: `[name]` or `[[name]]`.
fn is_header(line: &str) -> bool {
    line.trim_start().starts_with('[')
}

/// The file split at each table header, the text before the first one first.
fn split(text: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    for line in text.split_inclusive('\n') {
        if is_header(line) {
            parts.push(String::new());
        }
        parts.last_mut().expect("one").push_str(line);
    }
    parts
}

fn header_of(part: &str) -> &str {
    part.lines().next().unwrap_or_default().trim()
}

impl Layout {
    fn is_ours(&self, part: &str) -> bool {
        header_of(part) == self.header && part.contains(SCRIPT_NAME)
    }

    fn ours(&self, cmd: &Command) -> Vec<String> {
        let tables = (self.tables)(cmd).into_iter();
        tables
            .map(|body| format!("{}\n{body}", self.header))
            .collect()
    }

    pub(crate) fn status(&self, config: &Config, cmd: &Command) -> io::Result<Status> {
        let parts = split(config.text()?);
        let found: Vec<_> = parts.iter().filter(|part| self.is_ours(part)).collect();
        let found: Vec<_> = found
            .iter()
            .map(|part| part.trim_end().to_owned())
            .collect();
        let wanted: Vec<_> = self
            .ours(cmd)
            .iter()
            .map(|part| part.trim_end().to_owned())
            .collect();
        Ok(if found.is_empty() {
            Status::Missing
        } else if found == wanted {
            Status::Installed
        } else {
            Status::Partial
        })
    }

    pub(crate) fn install(&self, config: &Config, cmd: &Command) -> io::Result<()> {
        let parts = split(config.text()?);
        let had_ours = parts.iter().any(|part| self.is_ours(part));
        let mut kept: Vec<_> = parts
            .into_iter()
            .filter(|part| !self.is_ours(part))
            .collect();
        if let Some((table, content)) = self.table
            && !kept.iter().any(|part| header_of(part) == table)
        {
            kept.push(format!("{table}\n{content}"));
        }
        let mut text = kept.concat();
        for table in self.ours(cmd) {
            if !text.is_empty() && !text.ends_with("\n\n") {
                text.push_str(if text.ends_with('\n') { "\n" } else { "\n\n" });
            }
            text.push_str(&table);
        }
        if config.before.as_deref() == Some(text.as_bytes()) {
            return Ok(());
        }
        if !had_ours {
            config.back_up()?;
        }
        config.replace(text.as_bytes())
    }

    pub(crate) fn uninstall(&self, config: &Config) -> io::Result<()> {
        let parts = split(config.text()?);
        if !parts.iter().any(|part| self.is_ours(part)) {
            return Ok(());
        }
        let kept: Vec<_> = parts
            .into_iter()
            .filter(|part| !self.is_ours(part))
            .collect();
        let text = kept.concat();
        let backup_path = config.backup_path();
        let backup = fs::read_to_string(&backup_path).ok();
        let same = |old: &str| {
            let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
            let ours = self
                .table
                .map(|(table, content)| format!("{table}\n{content}"));
            squeeze(&text) == squeeze(old)
                || ours.is_some_and(|ours| squeeze(&text) == squeeze(&format!("{old}{ours}")))
        };
        match &backup {
            Some(old) if same(old) => config.replace(old.as_bytes())?,
            None if same("") => config.remove()?,
            _ => config.replace(text.trim_end().to_owned().add_line().as_bytes())?,
        }
        if backup.is_some() {
            fs::remove_file(backup_path)?;
        }
        Ok(())
    }
}

trait AddLine {
    fn add_line(self) -> String;
}

impl AddLine for String {
    fn add_line(mut self) -> String {
        if !self.is_empty() {
            self.push('\n');
        }
        self
    }
}
