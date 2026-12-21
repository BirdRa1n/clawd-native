//! Global shortcuts, as the original's `shortcut-actions.js` on macOS: which there are, how a
//! written combination is read, and how saved ones are cleaned up.

use crate::permission::Kind;
use serde_json::Value;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Show or hide the pet. Always on.
    TogglePet,
    /// The dashboard's keyboard mode. Unbound until chosen.
    QuickSelectSession,
    /// Allow the newest permission bubble. Only while there is one.
    PermissionAllow,
    /// Deny it.
    PermissionDeny,
}

impl Action {
    /// In the original's order, which decides who keeps a combination two want.
    pub const ALL: [Self; 4] = [
        Self::TogglePet,
        Self::QuickSelectSession,
        Self::PermissionAllow,
        Self::PermissionDeny,
    ];

    /// As the original saves it.
    pub fn id(self) -> &'static str {
        match self {
            Self::TogglePet => "togglePet",
            Self::QuickSelectSession => "quickSelectSession",
            Self::PermissionAllow => "permissionAllow",
            Self::PermissionDeny => "permissionDeny",
        }
    }

    /// Registered for as long as the app runs; the others only while they are useful.
    pub fn persistent(self) -> bool {
        matches!(self, Self::TogglePet | Self::QuickSelectSession)
    }

    pub fn default_accelerator(self) -> Option<Accelerator> {
        let written = match self {
            Self::TogglePet => "CommandOrControl+Shift+Alt+C",
            Self::QuickSelectSession => return None,
            Self::PermissionAllow => "CommandOrControl+Shift+Y",
            Self::PermissionDeny => "CommandOrControl+Shift+N",
        };
        Accelerator::parse(written)
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|a| *a == self).unwrap_or(0)
    }
}

/// A key with at least one modifier. On macOS *CommandOrControl* is ⌘ and *Control* is ⌃.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Accelerator {
    pub command: bool,
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    /// `A`–`Z`, `0`–`9`, `F1`–`F24`, or one of the original's named keys, such as `Space`.
    pub key: String,
}

const NAMED: [(&str, &str); 24] = [
    ("space", "Space"),
    ("spacebar", "Space"),
    ("tab", "Tab"),
    ("enter", "Enter"),
    ("return", "Enter"),
    ("escape", "Escape"),
    ("esc", "Escape"),
    ("up", "Up"),
    ("arrowup", "Up"),
    ("down", "Down"),
    ("arrowdown", "Down"),
    ("left", "Left"),
    ("arrowleft", "Left"),
    ("right", "Right"),
    ("arrowright", "Right"),
    ("backspace", "Backspace"),
    ("delete", "Delete"),
    ("del", "Delete"),
    ("insert", "Insert"),
    ("ins", "Insert"),
    ("home", "Home"),
    ("end", "End"),
    ("pageup", "PageUp"),
    ("pagedown", "PageDown"),
];

/// Combinations that would take a key every app needs, as the original's list.
const DANGEROUS: [&str; 20] = [
    "CommandOrControl+C",
    "CommandOrControl+V",
    "CommandOrControl+X",
    "CommandOrControl+Z",
    "CommandOrControl+A",
    "CommandOrControl+S",
    "CommandOrControl+Q",
    "CommandOrControl+W",
    "CommandOrControl+R",
    "Control+C",
    "Control+V",
    "Control+X",
    "Control+Z",
    "Control+A",
    "Control+S",
    "Control+Q",
    "Control+W",
    "Control+R",
    "Alt+F4",
    "F5",
];

#[derive(Clone, Copy, PartialEq)]
enum Modifier {
    Command,
    Control,
    Shift,
    Alt,
}

fn modifier(token: &str) -> Option<Modifier> {
    let token: String = token.chars().filter(|c| !c.is_whitespace()).collect();
    match token.to_lowercase().as_str() {
        "cmdorctrl" | "cmdorcontrol" | "commandorcontrol" | "commandorctrl" | "command" | "cmd"
        | "ctrl" => Some(Modifier::Command),
        "control" => Some(Modifier::Control),
        "shift" => Some(Modifier::Shift),
        "alt" | "option" | "opt" => Some(Modifier::Alt),
        _ => None,
    }
}

fn key(token: &str) -> Option<String> {
    let token = token.trim();
    let mut chars = token.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && c.is_ascii_alphanumeric()
    {
        return Some(c.to_ascii_uppercase().to_string());
    }
    let lower = token.to_ascii_lowercase();
    // F1 to F24, written without a leading zero.
    if let Some(digits) = lower.strip_prefix('f')
        && !digits.starts_with('0')
        && digits.chars().all(|c| c.is_ascii_digit())
        && let Ok(n) = digits.parse::<u8>()
        && (1..=24).contains(&n)
    {
        return Some(format!("F{n}"));
    }
    let squeezed: String = lower.chars().filter(|c| !c.is_whitespace()).collect();
    (NAMED.iter())
        .find(|(name, _)| *name == squeezed)
        .map(|(_, key)| (*key).to_owned())
}

impl Accelerator {
    /// Reads `Cmd+Shift+Y` and the original's other spellings; `None` when it is not one.
    pub fn parse(written: &str) -> Option<Self> {
        let parts = written.split('+').map(str::trim).filter(|p| !p.is_empty());
        let mut seen = Vec::new();
        let mut key_found = None;
        for part in parts {
            if let Some(m) = modifier(part) {
                if seen.contains(&m) {
                    return None;
                }
                seen.push(m);
                continue;
            }
            let k = self::key(part)?;
            if key_found.replace(k).is_some() {
                return None;
            }
        }
        let key = key_found?;
        if seen.is_empty() {
            return None;
        }
        Some(Self {
            command: seen.contains(&Modifier::Command),
            control: seen.contains(&Modifier::Control),
            shift: seen.contains(&Modifier::Shift),
            alt: seen.contains(&Modifier::Alt),
            key,
        })
    }

    pub fn is_dangerous(&self) -> bool {
        DANGEROUS.contains(&self.to_string().as_str())
    }
}

impl fmt::Display for Accelerator {
    /// As the original writes it: `CommandOrControl+Control+Shift+Alt+Key`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [
            (self.command, "CommandOrControl"),
            (self.control, "Control"),
            (self.shift, "Shift"),
            (self.alt, "Alt"),
        ] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(&self.key)
    }
}

/// The combination of each action; `None` is unbound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcuts([Option<Accelerator>; 4]);

impl Default for Shortcuts {
    fn default() -> Self {
        Self(Action::ALL.map(Action::default_accelerator))
    }
}

impl Shortcuts {
    pub fn get(&self, action: Action) -> Option<&Accelerator> {
        self.0[action.index()].as_ref()
    }

    /// The saved `shortcuts`, cleaned as the original: an empty value unbinds; anything
    /// unreadable or dangerous is the default; two actions never share a combination, and the
    /// one whose default it is keeps it.
    pub fn from_saved(saved: &Value) -> Self {
        let defaults = Self::default();
        let wanted = Action::ALL.map(|action| {
            let default = defaults.get(action).cloned();
            let Some(value) = saved.as_object().and_then(|saved| saved.get(action.id())) else {
                return default;
            };
            match value {
                Value::Null => None,
                Value::String(text) if text.is_empty() => None,
                Value::String(text) => match Accelerator::parse(text) {
                    Some(a) if !a.is_dangerous() => Some(a),
                    _ => default,
                },
                _ => default,
            }
        });
        let mut out: [Option<Option<Accelerator>>; 4] = Default::default();
        let mut taken: Vec<Accelerator> = Vec::new();
        for action in Action::ALL {
            let i = action.index();
            if wanted[i].is_some() && wanted[i] == defaults.0[i] {
                out[i] = Some(wanted[i].clone());
                taken.extend(wanted[i].clone());
            }
        }
        for action in Action::ALL {
            let i = action.index();
            if out[i].is_some() {
                continue;
            }
            let chosen = match &wanted[i] {
                None => None,
                Some(a) if taken.contains(a) => {
                    (defaults.0[i].clone()).filter(|default| !taken.contains(default))
                }
                Some(a) => Some(a.clone()),
            };
            taken.extend(chosen.clone());
            out[i] = Some(chosen);
        }
        Self(out.map(Option::flatten))
    }
}

/// The request the permission hotkeys answer: the newest tool bubble the owner can see, as
/// the original. Questions and plans need their own answer. Oldest first: `(id, kind, shown)`.
pub fn hotkey_target(waiting: impl IntoIterator<Item = (u64, Kind, bool)>) -> Option<u64> {
    (waiting.into_iter())
        .filter(|(_, kind, shown)| *kind == Kind::Tool && *shown)
        .map(|(id, ..)| id)
        .last()
}
