//! Hermes Agent and DeepSeek Harness: their own command line turns a plugin on, as the
//! original's `hooks/hermes-install.js` and `hooks/dsh-install.js` use it. We write the plugin's
//! files, and never their configuration.

use crate::file::invalid;
use crate::install::Status;
use crate::program::{program_in, run, search_folders};
use serde_json::{Value, json};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const MARKER: &str = ".clawd-native-managed.json";
const PLUGIN: &str = "clawd-native";
const HERMES: &str = include_str!("../../../hooks/clawd-native-hermes.py");
const HERMES_WAIT: Duration = Duration::from_secs(15);

const BRIDGE: &str = include_str!("../../../hooks/clawd-native-dsh.js");
const PACKAGE: &str = "@dsh-external/clawd-native-bridge";
const BRIDGE_FOLDER: &str = "clawd-native-dsh-";
/// It waits up to two minutes for a lock of its own.
const DSH_WAIT: Duration = Duration::from_secs(300);
const VERSION_WAIT: Duration = Duration::from_secs(15);
/// The versions the original was tried with: from each of these to the end of its minor.
const DSH_FIRST: [&str; 3] = ["0.1.0-rc.6", "0.2.0-rc.2", "0.3.0-rc.2"];
const DSH_APP: &str = "DeepSeek Harness.app/Contents/Resources/runtime/cli/bin/dsh";

fn from_env(name: &str, otherwise: PathBuf) -> PathBuf {
    std::env::var(name)
        .ok()
        .map(|value| PathBuf::from(value.trim()))
        .filter(|path| path.is_absolute())
        .unwrap_or(otherwise)
}

/// Where this program is, among the usual folders.
pub fn find_program(name: &str, home: &Path) -> Option<PathBuf> {
    let folders = search_folders(home);
    folders.iter().find_map(|folder| program_in(folder, name))
}

/// Runs an agent's program; its last words are the error.
fn call(command: &mut Command, home: &Path, wait: Duration) -> io::Result<String> {
    // Scripts look for their own interpreter, and the app's `PATH` is short.
    if let Ok(path) = std::env::join_paths(search_folders(home)) {
        command.env("PATH", path);
    }
    let output = run(command, wait)?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if output.status.success() {
        return Ok(text(&output.stdout));
    }
    let said = [text(&output.stderr), text(&output.stdout)];
    let said = said.iter().find(|text| !text.is_empty());
    let last = said.map_or("it failed", |text| text.lines().last().unwrap_or(text));
    Err(io::Error::other(last.chars().take(300).collect::<String>()))
}

fn write(path: &Path, text: &str) -> io::Result<()> {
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

fn marker(agent: &str) -> String {
    let about =
        json!({ "app": "clawd-native", "integration": agent, "managed": true, "version": 1 });
    format!("{about}\n")
}

fn remove_files(folder: &Path, files: &[(&str, String)]) -> io::Result<()> {
    for (name, _) in files {
        match fs::remove_file(folder.join(name)) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    // Python's own copies of ours.
    let cache = folder.join("__pycache__");
    for item in fs::read_dir(&cache).into_iter().flatten().flatten() {
        if item.file_name().to_string_lossy().starts_with("__init__.") {
            fs::remove_file(item.path())?;
        }
    }
    let _ = fs::remove_dir(cache);
    // Only when nothing else is left in it.
    let _ = fs::remove_dir(folder);
    Ok(())
}

// Hermes Agent

pub(crate) fn hermes_home(home: &Path) -> PathBuf {
    // Its installer for Windows has a folder of its own.
    let local = home.join("AppData/Local/hermes");
    let is_there = local.join("config.yaml").is_file() || hermes_program(&local).is_file();
    let usual = if cfg!(windows) && is_there {
        local
    } else {
        home.join(".hermes")
    };
    from_env("HERMES_HOME", usual)
}

/// The one that comes with a home of Hermes.
fn hermes_program(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) {
        "hermes-agent/venv/Scripts/hermes.exe"
    } else {
        "hermes-agent/venv/bin/hermes"
    })
}

/// Hermes's home and those of its profiles, each with plugins of its own.
fn hermes_homes(root: &Path) -> Vec<PathBuf> {
    let profiles = fs::read_dir(root.join("profiles"));
    let mut homes: Vec<PathBuf> = (profiles.into_iter().flatten().flatten())
        .map(|item| item.path())
        .filter(|path| path.join("config.yaml").is_file() || hermes_folder(path).is_dir())
        .collect();
    homes.sort();
    homes.insert(0, root.to_owned());
    homes
}

fn hermes_folder(home: &Path) -> PathBuf {
    home.join("plugins").join(PLUGIN)
}

fn hermes_files() -> [(&'static str, String); 3] {
    let events = [
        "on_session_start",
        "pre_llm_call",
        "post_llm_call",
        "pre_tool_call",
        "post_tool_call",
        "on_session_end",
        "on_session_finalize",
        "on_session_reset",
    ];
    let about = format!(
        "name: {PLUGIN}\nversion: \"1.0.0\"\n\
         description: \"Tells the desktop pet what Hermes Agent is doing.\"\n\
         author: \"clawd-native\"\n\nhooks:\n  - {}\n",
        events.join("\n  - ")
    );
    [
        ("plugin.yaml", about),
        ("__init__.py", HERMES.to_owned()),
        (MARKER, marker("hermes")),
    ]
}

/// The plugin for a Hermes Agent on another computer: its name, the file that says it is ours,
/// and its files.
pub fn hermes_plugin() -> (&'static str, &'static str, [(&'static str, String); 3]) {
    (PLUGIN, MARKER, hermes_files())
}

/// Whether `plugins.enabled` of a `config.yaml` names ours, as the original reads it.
fn hermes_enabled(config: &str) -> bool {
    let is_ours = |text: &str| text.trim().trim_matches(['"', '\'']) == PLUGIN;
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut lines = (config.lines())
        .skip_while(|line| line.trim_end() != "plugins:")
        .skip(1)
        .take_while(|line| line.trim().is_empty() || line.starts_with([' ', '-', '\t', '#']));
    while let Some(line) = lines.next() {
        let Some(rest) = line.trim().strip_prefix("enabled:") else {
            continue;
        };
        let rest = rest.trim();
        if let Some(list) = rest.strip_prefix('[') {
            return list.trim_end_matches(']').split(',').any(is_ours);
        }
        let depth = indent(line);
        return lines
            .take_while(|line| {
                let text = line.trim_start();
                text.is_empty() || text.starts_with(['-', '#']) || indent(line) > depth
            })
            .filter_map(|line| line.trim().strip_prefix('-'))
            .any(is_ours);
    }
    false
}

pub(crate) fn hermes_status(home: &Path) -> Status {
    let root = hermes_home(home);
    if !root.is_dir() {
        return Status::NoAgent;
    }
    let mut any = false;
    let mut all = true;
    for home in hermes_homes(&root) {
        let folder = hermes_folder(&home);
        let same = |(name, text): &(&str, String)| {
            fs::read(folder.join(name)).is_ok_and(|bytes| bytes == text.as_bytes())
        };
        let config = fs::read_to_string(home.join("config.yaml")).unwrap_or_default();
        let enabled = hermes_enabled(&config);
        all &= enabled && hermes_files().iter().all(same);
        any |= enabled || folder.join(MARKER).is_file();
    }
    match (all, any) {
        (true, _) => Status::Installed,
        (_, true) => Status::Partial,
        _ => Status::Missing,
    }
}

fn hermes(home: &Path, target: &Path, verb: &str) -> io::Result<String> {
    let own = hermes_program(&hermes_home(home));
    let program = Some(own)
        .filter(|path| path.is_file())
        .or_else(|| find_program("hermes", home))
        .ok_or_else(|| {
            io::Error::new(
                ErrorKind::NotFound,
                format!("the hermes command was not found; run: hermes plugins {verb} {PLUGIN}"),
            )
        })?;
    let mut command = Command::new(program);
    command.args(["plugins", verb, PLUGIN]);
    command.env("HERMES_HOME", target);
    call(&mut command, home, HERMES_WAIT)
}

pub(crate) fn hermes_install(home: &Path) -> io::Result<()> {
    let root = hermes_home(home);
    if !root.is_dir() {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            format!("{} does not exist", root.display()),
        ));
    }
    let homes = hermes_homes(&root);
    for target in &homes {
        let folder = hermes_folder(target);
        let is_link = fs::symlink_metadata(&folder).is_ok_and(|it| it.is_symlink());
        if is_link || (folder.exists() && !folder.join(MARKER).is_file()) {
            return Err(io::Error::new(
                ErrorKind::AlreadyExists,
                format!("{} is not ours", folder.display()),
            ));
        }
    }
    let mut failed = None;
    for target in &homes {
        let folder = hermes_folder(target);
        // The marker first: what follows it is ours to take away.
        for (name, text) in hermes_files().iter().rev() {
            write(&folder.join(name), text)?;
        }
        if let Err(error) = hermes(home, target, "enable") {
            failed.get_or_insert(error);
        }
    }
    failed.map_or(Ok(()), Err)
}

pub(crate) fn hermes_uninstall(home: &Path) -> io::Result<()> {
    let mut failed = None;
    for target in hermes_homes(&hermes_home(home)) {
        let folder = hermes_folder(&target);
        // Without a configuration some versions of Hermes would make one.
        let config = fs::read_to_string(target.join("config.yaml")).unwrap_or_default();
        if hermes_enabled(&config)
            && let Err(error) = hermes(home, &target, "disable")
        {
            failed.get_or_insert(error);
        }
        if folder.join(MARKER).is_file() {
            remove_files(&folder, &hermes_files())?;
        }
    }
    failed.map_or(Ok(()), Err)
}

// DeepSeek Harness

pub(crate) fn dsh_home(home: &Path) -> PathBuf {
    from_env("DSH_HOME", home.join(".dsh"))
}

fn dsh_files() -> [(&'static str, String); 4] {
    let package = json!({
        "name": PACKAGE,
        "version": "1.0.0",
        "private": true,
        "type": "module",
        "description": "Tells the desktop pet what DeepSeek Harness is doing.",
        "main": "./index.js",
        "exports": { ".": "./index.js" },
        "license": "AGPL-3.0-only",
        "dsh": { "bundle": { "patch": "./cordis.patch.yml" } },
    });
    let patch = format!(
        "- insert:\n    - id: clawd-native-bridge\n      name: '{PACKAGE}'\n      config: {{}}\n"
    );
    [
        (MARKER, marker("deepseek-harness")),
        ("index.js", BRIDGE.to_owned()),
        ("cordis.patch.yml", patch),
        ("package.json", format!("{package:#}\n")),
    ]
}

fn bridges(home: &Path) -> PathBuf {
    home.join(".clawd-native/dsh")
}

/// The bridge's folder. Each version has its own: DeepSeek Harness does not load a package again
/// when only its files change.
pub fn dsh_bridge(home: &Path) -> PathBuf {
    let all: String = dsh_files().into_iter().map(|(_, text)| text).collect();
    let hash = crate::custom::sha256(all.as_bytes());
    let hex: String = hash[..6].iter().map(|b| format!("{b:02x}")).collect();
    bridges(home).join(format!("{BRIDGE_FOLDER}{hex}"))
}

/// How a profile knows the bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Known {
    /// It has no profile: it was never opened.
    NoProfile,
    No,
    /// An old one, or one turned off.
    Partly,
    Yes,
}

fn profile(home: &Path, name: &str) -> io::Result<Known> {
    let path = dsh_home(home)
        .join("profiles")
        .join(name)
        .join("package.json");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Known::NoProfile),
        Err(error) => return Err(error),
    };
    let manifest: Value = serde_json::from_str(&text)
        .map_err(|error| invalid(format!("{}: {error}", path.display())))?;
    let spec = manifest["dependencies"].get(PACKAGE);
    let bundles = manifest["dsh"]["profile"]["bundles"].as_array();
    let bundled = bundles.is_some_and(|list| list.iter().any(|name| name == PACKAGE));
    let from = spec.and_then(Value::as_str).and_then(|spec| {
        Some(
            spec.trim_end_matches(['/', '\\'])
                .rsplit_once(['/', '\\'])?
                .1
                .to_owned(),
        )
    });
    match &from {
        None if spec.is_none() && !bundled => return Ok(Known::No),
        Some(from) if from.starts_with(BRIDGE_FOLDER) => {}
        None if spec.is_none() => {}
        _ => {
            return Err(invalid(format!(
                "{} has a {PACKAGE} that is not ours",
                path.display()
            )));
        }
    }
    let bridge = dsh_bridge(home);
    let current = bridge.file_name().map(|name| name.to_string_lossy());
    let whole = dsh_files()
        .iter()
        .all(|(name, text)| fs::read(bridge.join(name)).is_ok_and(|b| b == text.as_bytes()));
    Ok(
        if bundled && whole && from.as_deref() == current.as_deref() {
            Known::Yes
        } else {
            Known::Partly
        },
    )
}

const PROFILES: [&str; 2] = ["web", "desktop"];

pub(crate) fn dsh_status(home: &Path) -> Status {
    if !dsh_home(home).is_dir() {
        return Status::NoAgent;
    }
    let mut found = Vec::new();
    for name in PROFILES {
        match profile(home, name) {
            Ok(known) => found.push(known),
            Err(error) => return Status::Unreadable(error.to_string()),
        }
    }
    found.retain(|known| *known != Known::NoProfile);
    if !found.is_empty() && found.iter().all(|known| *known == Known::Yes) {
        Status::Installed
    } else if found.iter().all(|known| *known == Known::No) {
        Status::Missing
    } else {
        Status::Partial
    }
}

/// The program for a profile: the `dsh` command for the web one, and the app's own for the
/// desktop one.
fn dsh_program(home: &Path, profile: &str) -> Option<PathBuf> {
    if profile == "web" {
        return find_program("dsh", home);
    }
    [PathBuf::from("/Applications"), home.join("Applications")]
        .into_iter()
        .map(|folder| folder.join(DSH_APP))
        .find(|path| path.is_file())
}

fn dsh(
    home: &Path,
    profile: &str,
    program: &Path,
    args: &[&str],
    wait: Duration,
) -> io::Result<String> {
    let mut command = Command::new(program);
    command.args(args).env("DSH_HOME", dsh_home(home));
    if profile == "desktop" {
        // The app's program, run as Node.
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("ELECTRON_") || name == "NODE_OPTIONS" {
                command.env_remove(name);
            }
        }
        command.env("ELECTRON_RUN_AS_NODE", "1").current_dir(home);
    }
    call(&mut command, home, wait)
}

/// `a.b.c-pre`, strictly; `None` for anything else.
fn version(text: &str) -> Option<([u64; 3], Vec<Part>)> {
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (text, None),
    };
    let mut numbers = core.split('.').map(|part| part.parse::<u64>().ok());
    let core = [numbers.next()??, numbers.next()??, numbers.next()??];
    if numbers.next().is_some() {
        return None;
    }
    let part = |text: &str| {
        let fine = !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        fine.then(|| match text.parse() {
            Ok(number) => Part::Number(number),
            Err(_) => Part::Word(text.to_owned()),
        })
    };
    let pre = match pre {
        Some(pre) => pre.split('.').map(part).collect::<Option<_>>()?,
        // A release comes after all that lead to it.
        None => vec![Part::Release],
    };
    Some((core, pre))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
    Release,
}

/// Whether the original was tried with this version's minor.
pub fn dsh_supports(said: &str) -> bool {
    let words = said.lines().map(str::trim).filter_map(|line| {
        let word = line.strip_prefix("dsh ").unwrap_or(line).trim();
        (word.starts_with(|c: char| c.is_ascii_digit()) && !word.contains(' ')).then_some(word)
    });
    let words: Vec<&str> = words.collect();
    let [word] = words[..] else { return false };
    let Some(found) = version(word) else {
        return false;
    };
    DSH_FIRST
        .iter()
        .filter_map(|first| version(first))
        .any(|first| first.0[..2] == found.0[..2] && found >= first)
}

pub(crate) fn dsh_install(home: &Path) -> io::Result<()> {
    let root = dsh_home(home);
    if !root.is_dir() {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            format!("{} does not exist", root.display()),
        ));
    }
    let bridge = dsh_bridge(home);
    let mut done = 0;
    let mut failed = None;
    for name in PROFILES {
        let known = match profile(home, name) {
            Ok(Known::Yes) => {
                done += 1;
                continue;
            }
            Ok(known) => known,
            Err(error) => {
                failed.get_or_insert(error);
                continue;
            }
        };
        let Some(program) = dsh_program(home, name) else {
            if known != Known::NoProfile {
                failed.get_or_insert(io::Error::new(
                    ErrorKind::NotFound,
                    format!("the dsh command for the {name} profile was not found"),
                ));
            }
            continue;
        };
        // The app makes its own profile the first time it opens.
        if name == "desktop" && known == Known::NoProfile {
            continue;
        }
        let connect = || {
            let said = dsh(home, name, &program, &["--version"], VERSION_WAIT)?;
            if !dsh_supports(&said) {
                let said: String = said.chars().take(60).collect();
                return Err(io::Error::other(format!(
                    "DeepSeek Harness {said} is not one this was made for"
                )));
            }
            for (name, text) in dsh_files() {
                write(&bridge.join(name), &text)?;
            }
            if known == Known::Partly {
                // `add` neither replaces a package nor turns it on again.
                let args = ["plugin", "--profile", name, "remove", PACKAGE];
                dsh(home, name, &program, &args, DSH_WAIT)?;
            }
            let path = bridge.to_string_lossy();
            let args = ["plugin", "--profile", name, "add", &path];
            dsh(home, name, &program, &args, DSH_WAIT)?;
            match profile(home, name)? {
                Known::Yes => Ok(()),
                _ => Err(io::Error::other(format!(
                    "DeepSeek Harness did not keep the plugin in its {name} profile"
                ))),
            }
        };
        match connect() {
            Ok(()) => done += 1,
            Err(error) => {
                failed.get_or_insert(error);
            }
        }
    }
    drop_old_bridges(home);
    match failed {
        Some(error) => Err(error),
        None if done == 0 => Err(io::Error::new(
            ErrorKind::NotFound,
            "neither the dsh command nor an opened DeepSeek Harness app was found",
        )),
        None => Ok(()),
    }
}

/// The folders of bridges that no profile lists.
fn drop_old_bridges(home: &Path) {
    let mut listed = String::new();
    for name in PROFILES {
        let path = dsh_home(home).join("profiles").join(name);
        match fs::read_to_string(path.join("package.json")) {
            Ok(text) => listed.push_str(&text),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            // In doubt they stay.
            Err(_) => return,
        }
    }
    for item in fs::read_dir(bridges(home)).into_iter().flatten().flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with(BRIDGE_FOLDER) && !listed.contains(&name) {
            let _ = remove_files(&item.path(), &dsh_files());
        }
    }
    let _ = fs::remove_dir(bridges(home));
}

pub(crate) fn dsh_uninstall(home: &Path) -> io::Result<()> {
    let mut failed = None;
    for name in PROFILES {
        let taken = match profile(home, name) {
            Ok(Known::NoProfile | Known::No) => continue,
            Ok(_) => dsh_program(home, name)
                .ok_or_else(|| {
                    let text = format!(
                        "the dsh command was not found; run: dsh plugin --profile {name} remove {PACKAGE}"
                    );
                    io::Error::new(ErrorKind::NotFound, text)
                })
                .and_then(|program| {
                    let args = ["plugin", "--profile", name, "remove", PACKAGE];
                    dsh(home, name, &program, &args, DSH_WAIT)
                }),
            Err(error) => Err(error),
        };
        if let Err(error) = taken {
            failed.get_or_insert(error);
        }
    }
    drop_old_bridges(home);
    failed.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_hermes_turned_on() {
        for (config, on) in [
            (
                "plugins:\n  enabled:\n    - other\n    - clawd-native\n",
                true,
            ),
            (
                "plugins:\n  enabled:\n  - \"clawd-native\"\nmodel: x\n",
                true,
            ),
            ("plugins:\n  enabled: [other, 'clawd-native']\n", true),
            (
                "plugins:\n  enabled:\n    - other\n  disabled:\n    - clawd-native\n",
                false,
            ),
            ("plugins:\n  enabled: []\n", false),
            ("other:\n  enabled:\n    - clawd-native\n", false),
            (
                "model: x\nplugins:\n  enabled:\n    - other\ntools:\n  - clawd-native\n",
                false,
            ),
            ("", false),
        ] {
            assert_eq!(hermes_enabled(config), on, "{config}");
        }
    }

    #[test]
    fn only_versions_the_original_was_tried_with() {
        for said in [
            "0.1.0-rc.6",
            "dsh 0.1.5-rc.1",
            "0.2.0",
            "0.3.0-rc.2\n",
            "0.3.4-alpha.1",
        ] {
            assert!(dsh_supports(said), "{said}");
        }
        for said in [
            "0.1.0-rc.5",
            "0.2.0-rc.1",
            "0.4.0",
            "0.4.0-rc.1",
            "1.0.0",
            "0.3.0+build",
            "0.3",
            "",
            "v0.3.0",
            "0.3.0\n0.2.0",
            "not a version",
        ] {
            assert!(!dsh_supports(said), "{said}");
        }
    }
}
