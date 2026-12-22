//! Installs and removes the agents that take a plugin instead of a hook, as the original's
//! `hooks/pi-install.js`, `hooks/omp-install.js` and `hooks/opencode-family-install.js`.
//!
//! - Pi and Oh My Pi load every folder of their `agent/extensions`: ours is a folder of its own,
//!   with a marker that says it is ours. Only a folder with the marker is ever removed.
//! - OpenCode and MiMo Code load the folders listed in their configuration's `plugin` array: our
//!   folders stay under `~/.clawd-native/plugins`, and only our entries in the array change.

use crate::file::{Config, invalid};
use crate::install::Status;
use serde_json::{Map, Value, json};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const PI_CORE: (&str, &str) = (
    "clawd-native-pi.js",
    include_str!("../../../hooks/clawd-native-pi.js"),
);
const OPENCODE_CORE: (&str, &str) = (
    "clawd-native-opencode.mjs",
    include_str!("../../../hooks/clawd-native-opencode.mjs"),
);
/// Says the extension folder is ours, so removing it never takes the user's.
const MARKER: &str = ".clawd-native-managed.json";
const FOLDER: &str = "clawd-native";

pub enum Kind {
    /// A folder of its own in `extensions`.
    Extension { extensions: &'static str },
    /// An entry in the `plugin` array of the first configuration file that exists, else of
    /// the first one.
    Listed {
        config: &'static str,
        files: &'static [&'static str],
    },
}

pub struct Plugin {
    pub agent: &'static str,
    /// Must exist: the agent is installed.
    pub folder: &'static str,
    pub kind: Kind,
}

pub static PLUGINS: &[Plugin] = &[
    Plugin {
        agent: "pi",
        folder: ".pi/agent",
        kind: Kind::Extension {
            extensions: ".pi/agent/extensions",
        },
    },
    Plugin {
        agent: "omp",
        folder: ".omp/agent",
        kind: Kind::Extension {
            extensions: ".omp/agent/extensions",
        },
    },
    Plugin {
        agent: "opencode",
        folder: ".config/opencode",
        kind: Kind::Listed {
            config: ".config/opencode",
            files: &["opencode.jsonc", "opencode.json", "config.json"],
        },
    },
    Plugin {
        agent: "mimocode",
        folder: ".config/mimocode",
        kind: Kind::Listed {
            config: ".config/mimocode",
            files: &["mimocode.jsonc", "mimocode.json", "config.json"],
        },
    },
];

pub fn find(agent: &str) -> Option<&'static Plugin> {
    PLUGINS.iter().find(|plugin| plugin.agent == agent)
}

impl Plugin {
    /// The files we write, and where.
    fn files(&self, home: &Path) -> Vec<(PathBuf, String)> {
        match self.kind {
            Kind::Extension { extensions } => {
                let folder = home.join(extensions).join(FOLDER);
                let entry = format!(
                    "// Installed by clawd-native: tells the desktop pet what {name} is doing.\n\
                     // Removing the integration from clawd-native removes this folder.\n\
                     import core from \"./{core}\";\n\n\
                     export default function clawdNative(api: any): void {{\n  \
                     ((core as any).default || core).attach(api, \"{agent}\");\n}}\n",
                    name = if self.agent == "pi" { "Pi" } else { "Oh My Pi" },
                    core = PI_CORE.0,
                    agent = self.agent,
                );
                let marker = format!(
                    "{}\n",
                    json!({ "app": "clawd-native", "integration": self.agent, "managed": true, "version": 1 })
                );
                vec![
                    (folder.join("index.ts"), entry),
                    (folder.join(PI_CORE.0), PI_CORE.1.to_owned()),
                    (folder.join(MARKER), marker),
                ]
            }
            Kind::Listed { .. } => {
                let plugins = plugins_folder(home);
                let folder = self.listed_folder(home);
                let entry = format!(
                    "// Installed by clawd-native: tells the desktop pet what this agent is doing.\n\
                     // One export only: the loader calls every export.\n\
                     import {{ createPlugin }} from \"../{core}\";\n\n\
                     export default createPlugin(\"{agent}\");\n",
                    core = OPENCODE_CORE.0,
                    agent = self.agent,
                );
                let package = format!(
                    "{}\n",
                    serde_json::to_string_pretty(&json!({
                        "name": format!("clawd-native-{}", self.agent),
                        "version": "1.0.0",
                        "type": "module",
                        "main": "index.mjs",
                        "private": true,
                        "license": "AGPL-3.0-only"
                    }))
                    .unwrap_or_default()
                );
                vec![
                    (plugins.join(OPENCODE_CORE.0), OPENCODE_CORE.1.to_owned()),
                    (folder.join("index.mjs"), entry),
                    (folder.join("package.json"), package),
                ]
            }
        }
    }

    /// Our plugin folder, for a listed plugin.
    pub fn listed_folder(&self, home: &Path) -> PathBuf {
        plugins_folder(home).join(format!("clawd-native-{}", self.agent))
    }

    /// The configuration file that wins, for a listed plugin.
    pub fn config_in(&self, home: &Path) -> Option<PathBuf> {
        let Kind::Listed { config, files } = self.kind else {
            return None;
        };
        let folder = home.join(config);
        let found = files
            .iter()
            .map(|name| folder.join(name))
            .find(|path| path.exists());
        Some(found.unwrap_or_else(|| {
            // The agent's own default.
            folder.join(if self.agent == "opencode" {
                "opencode.json"
            } else {
                files[0]
            })
        }))
    }

    pub fn status(&self, home: &Path) -> Status {
        if !home.join(self.folder).is_dir() {
            return Status::NoAgent;
        }
        let files = self.files(home);
        let same = files
            .iter()
            .all(|(path, text)| fs::read(path).is_ok_and(|bytes| bytes == text.as_bytes()));
        let any = files.iter().any(|(path, _)| path.exists());
        let (listed, mentioned) = match self.kind {
            Kind::Extension { .. } => (true, false),
            Kind::Listed { .. } => {
                let path = self.config_in(home).unwrap_or_default();
                let root = match Config::read(&path).and_then(|config| parse(&config)) {
                    Ok(root) => root,
                    Err(error) => return Status::Unreadable(error.to_string()),
                };
                let name = format!("clawd-native-{}", self.agent);
                let list = root.get("plugin").and_then(Value::as_array);
                let wanted = self.listed_folder(home).to_string_lossy().into_owned();
                (
                    list.is_some_and(|list| {
                        list.iter().any(|entry| entry.as_str() == Some(&wanted))
                    }),
                    list.is_some_and(|list| list.iter().any(|entry| is_ours(entry, &name))),
                )
            }
        };
        if same && listed {
            Status::Installed
        } else if any || mentioned {
            Status::Partial
        } else {
            Status::Missing
        }
    }

    /// Writes our plugin, or brings it up to date.
    pub fn install(&self, home: &Path) -> io::Result<()> {
        let folder = home.join(self.folder);
        if !folder.is_dir() {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                format!("{} does not exist", folder.display()),
            ));
        }
        if let Kind::Extension { extensions } = self.kind {
            let ours = home.join(extensions).join(FOLDER);
            if ours.exists() && !ours.join(MARKER).is_file() {
                return Err(io::Error::new(
                    ErrorKind::AlreadyExists,
                    format!("{} is not ours", ours.display()),
                ));
            }
        }
        // The configuration is checked before anything is written.
        let config = match self.kind {
            Kind::Listed { .. } => {
                let config = Config::read(&self.config_in(home).unwrap_or_default())?;
                Some((parse(&config)?, config))
            }
            Kind::Extension { .. } => None,
        };
        for (path, text) in self.files(home) {
            write_if_changed(&path, &text)?;
        }
        let Some((mut root, config)) = config else {
            return Ok(());
        };
        let wanted = self.listed_folder(home).to_string_lossy().into_owned();
        let list = match root
            .entry("plugin")
            .or_insert_with(|| Value::Array(Vec::new()))
        {
            Value::Array(list) => list,
            _ => return Err(invalid("\"plugin\" is not a list".into())),
        };
        let name = format!("clawd-native-{}", self.agent);
        match list.iter().position(|entry| is_ours(entry, &name)) {
            Some(at) if list[at] == Value::String(wanted.clone()) => return Ok(()),
            // An old place: moved in place.
            Some(at) => list[at] = Value::String(wanted),
            None => list.push(Value::String(wanted)),
        }
        config.back_up()?;
        config.replace(pretty(&Value::Object(root)).as_bytes())
    }

    /// Removes our plugin. Gives back the configuration as it was, if nothing else changed.
    pub fn uninstall(&self, home: &Path) -> io::Result<()> {
        match self.kind {
            Kind::Extension { extensions } => {
                let ours = home.join(extensions).join(FOLDER);
                if !ours.join(MARKER).is_file() {
                    return Ok(());
                }
                for (path, _) in self.files(home) {
                    remove(&path)?;
                }
                // Only if nothing else is left in it.
                match fs::remove_dir(&ours) {
                    Err(error) if error.kind() != ErrorKind::NotFound => {
                        return Err(io::Error::other(format!(
                            "{} has other files: left there",
                            ours.display()
                        )));
                    }
                    _ => {}
                }
            }
            Kind::Listed { config, files } => {
                let name = format!("clawd-native-{}", self.agent);
                // Every candidate: an entry left in one that is not read now could come back.
                for file in files {
                    unlist(&Config::read(&home.join(config).join(file))?, &name)?;
                }
                let folder = self.listed_folder(home);
                for (path, _) in self.files(home).iter().skip(1) {
                    remove(path)?;
                }
                let _ = fs::remove_dir(&folder);
                // The shared core, once no plugin of ours is left.
                let plugins = plugins_folder(home);
                let others = fs::read_dir(&plugins)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|item| {
                        item.file_name()
                            .to_string_lossy()
                            .starts_with("clawd-native-")
                            && item.path().is_dir()
                    });
                if !others {
                    remove(&plugins.join(OPENCODE_CORE.0))?;
                    let _ = fs::remove_dir(&plugins);
                }
            }
        }
        Ok(())
    }
}

/// Where our OpenCode family plugins stay.
pub fn plugins_folder(home: &Path) -> PathBuf {
    home.join(".clawd-native/plugins")
}

/// An absolute path ending in our folder's name. Package names (`@vendor/x`) are never ours.
fn is_ours(entry: &Value, name: &str) -> bool {
    let Some(text) = entry.as_str() else {
        return false;
    };
    let text = text.replace('\\', "/");
    let absolute = text.starts_with('/') || text.get(1..3) == Some(":/");
    absolute && text.trim_end_matches('/').rsplit('/').next() == Some(name)
}

fn unlist(config: &Config, name: &str) -> io::Result<()> {
    if config.before.is_none() {
        return Ok(());
    }
    let mut root = parse(config)?;
    let Some(Value::Array(list)) = root.get_mut("plugin") else {
        return Ok(());
    };
    let before = list.len();
    list.retain(|entry| !is_ours(entry, name));
    if list.len() == before {
        return Ok(());
    }
    if list.is_empty() {
        root.remove("plugin");
    }
    let backup_path = config.backup_path();
    let backup = fs::read(&backup_path).ok();
    let old = backup.as_deref().and_then(|bytes| {
        parse(&Config {
            path: backup_path.clone(),
            before: Some(bytes.to_vec()),
        })
        .ok()
        .map(without_empty_list)
    });
    match (&backup, old) {
        (Some(bytes), Some(old)) if old == root => config.replace(bytes)?,
        (None, _) if root.is_empty() && is_ours_alone(config) => config.remove()?,
        _ => config.replace(pretty(&Value::Object(root)).as_bytes())?,
    }
    if backup.is_some() {
        fs::remove_file(backup_path)?;
    }
    Ok(())
}

/// The file held nothing but our entry: we made it.
fn is_ours_alone(config: &Config) -> bool {
    parse(config).is_ok_and(|root| root.len() == 1 && root.contains_key("plugin"))
}

fn without_empty_list(mut root: Map<String, Value>) -> Map<String, Value> {
    if root
        .get("plugin")
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty)
    {
        root.remove("plugin");
    }
    root
}

/// The configuration as JSON. A file with comments (JSONC) is left alone: rewriting it would
/// lose them.
fn parse(config: &Config) -> io::Result<Map<String, Value>> {
    if config.before.is_none() {
        return Ok(Map::new());
    }
    let text = config.text()?;
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str(text) {
        Ok(Value::Object(root)) => Ok(root),
        Ok(_) => Err(invalid("not a JSON object".into())),
        Err(error) => Err(invalid(format!(
            "not plain JSON (comments are not rewritten): {error}"
        ))),
    }
}

fn pretty(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

fn write_if_changed(path: &Path, text: &str) -> io::Result<()> {
    if fs::read(path).is_ok_and(|bytes| bytes == text.as_bytes()) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // The agent can load it at any moment.
    let draft = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&draft, text)?;
    fs::rename(&draft, path)
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
