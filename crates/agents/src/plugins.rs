//! Installs and removes the agents that take a plugin instead of a hook, as the original's
//! `hooks/pi-install.js`, `hooks/omp-install.js` and `hooks/opencode-family-install.js`.
//!
//! - Pi and Oh My Pi load every folder of their `agent/extensions`: ours is a folder of its own,
//!   with a marker that says it is ours. Only a folder with the marker is ever removed.
//! - OpenCode and MiMo Code load the folders listed in their configuration's `plugin` array: our
//!   folders stay under `~/.clawd-native/plugins`, and only our entries in the array change.

use crate::cli_plugins as cli;
use crate::file::{Config, invalid};
use crate::install::Status;
use crate::program::{Version, search_folders, version};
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
/// OpenCode 2 reads another list, `plugins`, of plugins of another form.
const OPENCODE_V2: &str = "clawd-native-opencode-v2";
const OPENCLAW: &str = include_str!("../../../hooks/clawd-native-openclaw.js");
const OPENCLAW_CONFIG: &str = ".openclaw/openclaw.json";
/// Says the extension folder is ours, so removing it never takes the user's.
const MARKER: &str = ".clawd-native-managed.json";
const FOLDER: &str = "clawd-native";

pub enum Kind {
    /// A folder of its own in `extensions`.
    Extension {
        extensions: &'static str,
    },
    /// An entry in the `plugin` array of the first configuration file that exists, else of
    /// the first one.
    Listed {
        config: &'static str,
        files: &'static [&'static str],
    },
    /// Turned on by the agent's own command line.
    Hermes,
    Dsh,
    /// A path in `plugins.load.paths` of OpenClaw's configuration, and an entry that turns it on.
    OpenClaw,
}

pub struct Plugin {
    pub agent: &'static str,
    /// Must exist: the agent is installed.
    pub folder: &'static str,
    pub kind: Kind,
}

pub static PLUGINS: &[Plugin] = &[
    Plugin {
        agent: "hermes",
        folder: ".hermes",
        kind: Kind::Hermes,
    },
    Plugin {
        agent: "deepseek-harness",
        folder: ".dsh",
        kind: Kind::Dsh,
    },
    Plugin {
        agent: "openclaw",
        folder: ".openclaw",
        kind: Kind::OpenClaw,
    },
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
            // Theirs are in `cli_plugins`.
            Kind::Hermes | Kind::Dsh => Vec::new(),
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
            Kind::OpenClaw => {
                let folder = self.listed_folder(home);
                let about = json!({
                    "id": FOLDER,
                    "name": "Clawd Native",
                    "description": "Tells the desktop pet what OpenClaw is doing.",
                    "activation": { "onStartup": true },
                    "configSchema": { "type": "object", "additionalProperties": false, "properties": {} },
                });
                let package = json!({
                    "name": FOLDER,
                    "version": "1.0.0",
                    "private": true,
                    "type": "module",
                    "main": "./index.js",
                    "license": "AGPL-3.0-only",
                    "openclaw": {
                        "extensions": ["./index.js"],
                        "compat": { "pluginApi": ">=2026.5.0", "minGatewayVersion": "2026.5.0" },
                        "build": { "openclawVersion": "2026.5.7", "pluginSdkVersion": "2026.5.7" },
                    },
                });
                vec![
                    (folder.join("index.js"), OPENCLAW.to_owned()),
                    (folder.join("package.json"), pretty(&package)),
                    (folder.join("openclaw.plugin.json"), pretty(&about)),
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
                let mut files = vec![
                    (plugins.join(OPENCODE_CORE.0), OPENCODE_CORE.1.to_owned()),
                    (folder.join("index.mjs"), entry),
                    (folder.join("package.json"), package.clone()),
                ];
                if self.agent == "opencode" {
                    let folder = plugins.join(OPENCODE_V2);
                    let entry = format!(
                        "// Installed by clawd-native: tells the desktop pet what OpenCode 2 is doing.\n\
                         import {{ createPluginV2 }} from \"../{}\";\n\n\
                         export default createPluginV2(\"opencode\");\n",
                        OPENCODE_CORE.0,
                    );
                    files.push((folder.join("index.mjs"), entry));
                    files.push((folder.join("package.json"), package));
                }
                files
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
        match self.kind {
            Kind::Hermes => return cli::hermes_status(home),
            Kind::Dsh => return cli::dsh_status(home),
            _ => {}
        }
        if !home.join(self.folder).is_dir() {
            return Status::NoAgent;
        }
        let files = self.files(home);
        let same = files
            .iter()
            .all(|(path, text)| fs::read(path).is_ok_and(|bytes| bytes == text.as_bytes()));
        let any = files.iter().any(|(path, _)| path.exists());
        let (listed, mentioned) = match self.kind {
            Kind::Hermes | Kind::Dsh | Kind::Extension { .. } => (true, false),
            Kind::OpenClaw => {
                let read = Config::read(&home.join(OPENCLAW_CONFIG));
                let root = match read.and_then(|config| parse(&config)) {
                    Ok(root) => root,
                    Err(error) => return Status::Unreadable(error.to_string()),
                };
                let mut wanted = root.clone();
                let linked = self.link(&mut wanted, home).is_ok() && wanted == root;
                let left = self.unlink(&mut root.clone());
                (linked, !linked && left)
            }
            Kind::Listed { .. } => {
                let path = self.config_in(home).unwrap_or_default();
                let root = match Config::read(&path).and_then(|config| parse(&config)) {
                    Ok(root) => root,
                    Err(error) => return Status::Unreadable(error.to_string()),
                };
                let mut listed = 0;
                let mut mentioned = false;
                for (key, folder) in self.lists(home) {
                    let list = root.get(key).and_then(Value::as_array);
                    let mut ours = (list.into_iter().flatten())
                        .filter(|entry| is_ours(entry, name_of(&folder)))
                        .peekable();
                    mentioned |= ours.peek().is_some();
                    listed += usize::from(ours.any(|entry| *entry == path_value(&folder)));
                }
                // Each version of OpenCode refuses the other's: one of the two.
                (listed == 1, mentioned)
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

    /// The lists of the configuration that may have us, and what each has.
    fn lists(&self, home: &Path) -> Vec<(&'static str, PathBuf)> {
        let mut lists = vec![("plugin", self.listed_folder(home))];
        if self.agent == "opencode" {
            lists.push(("plugins", plugins_folder(home).join(OPENCODE_V2)));
        }
        lists
    }

    /// Adds OpenClaw's path and entry, and leaves the rest.
    fn link(&self, root: &mut Map<String, Value>, home: &Path) -> io::Result<()> {
        // The part we need may be in another file, which is not ours to follow.
        if includes(&Value::Object(root.clone())) {
            return Err(invalid("openclaw.json includes other files".into()));
        }
        fn child<'a>(
            map: &'a mut Map<String, Value>,
            key: &str,
        ) -> io::Result<&'a mut Map<String, Value>> {
            (map.entry(key).or_insert_with(|| json!({})))
                .as_object_mut()
                .ok_or_else(|| invalid(format!("\"{key}\" is not an object")))
        }
        let plugins = child(root, "plugins")?;
        let paths = child(plugins, "load")?
            .entry("paths")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| invalid("\"plugins.load.paths\" is not a list".into()))?;
        let name = format!("clawd-native-{}", self.agent);
        let wanted = Value::String(self.listed_folder(home).to_string_lossy().into_owned());
        match paths.iter().position(|entry| is_ours(entry, &name)) {
            Some(at) => paths[at] = wanted,
            None => paths.push(wanted),
        }
        let entry = child(child(plugins, "entries")?, FOLDER)?;
        entry.insert("enabled".into(), true.into());
        // The pet never needs what was said.
        child(entry, "hooks")?.insert("allowConversationAccess".into(), false.into());
        Ok(())
    }

    /// Takes them out. Says whether there was anything.
    fn unlink(&self, root: &mut Map<String, Value>) -> bool {
        let name = format!("clawd-native-{}", self.agent);
        let Some(plugins) = root.get_mut("plugins") else {
            return false;
        };
        let mut found = false;
        if let Some(paths) = plugins
            .pointer_mut("/load/paths")
            .and_then(Value::as_array_mut)
        {
            let before = paths.len();
            paths.retain(|entry| !is_ours(entry, &name));
            found = paths.len() != before;
        }
        if let Some(entries) = plugins.get_mut("entries").and_then(Value::as_object_mut) {
            found |= entries.shift_remove(FOLDER).is_some();
        }
        drop_empty(root);
        found
    }

    /// Writes our plugin, or brings it up to date.
    pub fn install(&self, home: &Path) -> io::Result<()> {
        match self.kind {
            Kind::Hermes => return cli::hermes_install(home),
            Kind::Dsh => return cli::dsh_install(home),
            _ => {}
        }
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
        if matches!(self.kind, Kind::OpenClaw) {
            let config = Config::read(&home.join(OPENCLAW_CONFIG))?;
            if config.before.is_none() {
                return Err(io::Error::new(
                    ErrorKind::NotFound,
                    "openclaw.json does not exist: set OpenClaw up first",
                ));
            }
            let before = parse(&config)?;
            let mut root = before.clone();
            self.link(&mut root, home)?;
            for (path, text) in self.files(home) {
                write_if_changed(&path, &text)?;
            }
            if root == before {
                return Ok(());
            }
            if !self.unlink(&mut before.clone()) {
                config.back_up()?;
            }
            return config.replace(pretty(&Value::Object(root)).as_bytes());
        }
        // The configuration is checked before anything is written.
        let config = match self.kind {
            Kind::Listed { .. } => {
                let config = Config::read(&self.config_in(home).unwrap_or_default())?;
                Some((parse(&config)?, config))
            }
            _ => None,
        };
        for (path, text) in self.files(home) {
            write_if_changed(&path, &text)?;
        }
        let Some((mut root, config)) = config else {
            return Ok(());
        };
        let before = root.clone();
        let lists = self.lists(home);
        let current = if lists.len() > 1 {
            self.reads(home, &root)
        } else {
            0
        };
        for (at, (key, folder)) in lists.iter().enumerate() {
            if at != current {
                take_out(&mut root, key, name_of(folder));
                continue;
            }
            let list = root
                .entry(*key)
                .or_insert_with(|| Value::Array(Vec::new()))
                .as_array_mut()
                .ok_or_else(|| invalid(format!("\"{key}\" is not a list")))?;
            let wanted = path_value(folder);
            match list
                .iter()
                .position(|entry| is_ours(entry, name_of(folder)))
            {
                // An old place: moved in place.
                Some(at) => list[at] = wanted,
                None => list.push(wanted),
            }
        }
        if root == before {
            return Ok(());
        }
        config.back_up()?;
        config.replace(pretty(&Value::Object(root)).as_bytes())
    }

    /// Which of [`Self::lists`] the OpenCode installed here reads. Without an answer, the one
    /// we are in stays, and the first is written: only a version 2 accepts the other.
    fn reads(&self, home: &Path, root: &Map<String, Value>) -> usize {
        let folders = search_folders(home);
        let programs = [home.join(".opencode/bin/opencode")]
            .into_iter()
            .chain(folders.iter().map(|folder| folder.join("opencode")));
        let found = programs
            .filter(|path| path.is_file())
            .find_map(|path| version(&path, &folders));
        if let Some(Version(major, ..)) = found {
            return usize::from(major >= 2);
        }
        let lists = self.lists(home);
        let has = |(key, folder): &(&str, PathBuf)| {
            let list = root.get(*key).and_then(Value::as_array);
            list.is_some_and(|list| list.iter().any(|entry| is_ours(entry, name_of(folder))))
        };
        lists.iter().position(has).unwrap_or(0)
    }

    /// Removes our plugin. Gives back the configuration as it was, if nothing else changed.
    pub fn uninstall(&self, home: &Path) -> io::Result<()> {
        match self.kind {
            Kind::Hermes => return cli::hermes_uninstall(home),
            Kind::Dsh => return cli::dsh_uninstall(home),
            Kind::OpenClaw => {
                let config = Config::read(&home.join(OPENCLAW_CONFIG))?;
                let mut root = parse(&config)?;
                if self.unlink(&mut root) {
                    let backup_path = config.backup_path();
                    let backup = fs::read(&backup_path).ok();
                    let old = |bytes: &Vec<u8>| {
                        let mut old = serde_json::from_slice::<Map<String, Value>>(bytes).ok()?;
                        drop_empty(&mut old);
                        Some(old)
                    };
                    match &backup {
                        Some(bytes) if old(bytes).as_ref() == Some(&root) => {
                            config.replace(bytes)?;
                        }
                        _ => config.replace(pretty(&Value::Object(root)).as_bytes())?,
                    }
                    if backup.is_some() {
                        fs::remove_file(backup_path)?;
                    }
                }
                for (path, _) in self.files(home) {
                    remove(&path)?;
                }
                let _ = fs::remove_dir(self.listed_folder(home));
            }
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
                // Every candidate: an entry left in one that is not read now could come back.
                for file in files {
                    unlist(
                        &Config::read(&home.join(config).join(file))?,
                        &self.lists(home),
                    )?;
                }
                let folder = self.listed_folder(home);
                for (path, _) in self.files(home).iter().skip(1) {
                    remove(path)?;
                }
                let _ = fs::remove_dir(&folder);
                if self.agent == "opencode" {
                    let _ = fs::remove_dir(plugins_folder(home).join(OPENCODE_V2));
                }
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

/// Whether the configuration takes parts from other files.
fn includes(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(includes),
        Value::Object(map) => map.iter().any(|(key, inner)| {
            key == "$include" || (key == "include" && inner.is_array()) || includes(inner)
        }),
        _ => false,
    }
}

/// Without the empty containers that adding our path makes.
fn drop_empty(root: &mut Map<String, Value>) {
    let Some(plugins) = root.get_mut("plugins").and_then(Value::as_object_mut) else {
        return;
    };
    let is_empty = |value: &Value| {
        value.is_null()
            || value.as_object().is_some_and(Map::is_empty)
            || value.as_array().is_some_and(Vec::is_empty)
    };
    if let Some(load) = plugins.get_mut("load").and_then(Value::as_object_mut) {
        load.retain(|key, value| key != "paths" || !is_empty(value));
    }
    plugins.retain(|key, value| !["load", "entries"].contains(&key.as_str()) || !is_empty(value));
    if plugins.is_empty() {
        root.shift_remove("plugins");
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

fn name_of(folder: &Path) -> &str {
    folder
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}

fn path_value(folder: &Path) -> Value {
    Value::String(folder.to_string_lossy().into_owned())
}

/// Takes our entry out of a list, and the list when that was all. Says whether it was there.
fn take_out(root: &mut Map<String, Value>, key: &str, name: &str) -> bool {
    let Some(Value::Array(list)) = root.get_mut(key) else {
        return false;
    };
    let before = list.len();
    list.retain(|entry| !is_ours(entry, name));
    let found = list.len() != before;
    if found && list.is_empty() {
        root.shift_remove(key);
    }
    found
}

fn unlist(config: &Config, lists: &[(&str, PathBuf)]) -> io::Result<()> {
    if config.before.is_none() {
        return Ok(());
    }
    let mut root = parse(config)?;
    let mut found = false;
    for (key, folder) in lists {
        found |= take_out(&mut root, key, name_of(folder));
    }
    if !found {
        return Ok(());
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
    parse(config).is_ok_and(|root| {
        root.len() == 1 && (root.contains_key("plugin") || root.contains_key("plugins"))
    })
}

fn without_empty_list(mut root: Map<String, Value>) -> Map<String, Value> {
    root.retain(|key, value| {
        !["plugin", "plugins"].contains(&key.as_str())
            || value.as_array().is_none_or(|list| !list.is_empty())
    });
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
