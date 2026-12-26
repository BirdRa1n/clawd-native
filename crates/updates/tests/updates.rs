//! Releases signed by `tools/sign-release.cjs` with a key of the test, and the change of files.

use extras::catalog::{Fetched, Fetcher};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use updates::{
    Lang, REPOSITORIES, Release, Swap, check, contents, download, only_one, read, remove_program,
    unpack, wait_for_end,
};

const MACS: [&str; 3] = ["macos-apple-silicon", "macos-intel", "macos-universal"];

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("clawd-updates-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        file
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn tool(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools")
        .join(name)
}

/// A release of 0.2.0 as the workflow makes it: its feed and the public key.
fn signed(folder: &Folder) -> (Vec<u8>, [u8; 32]) {
    let (secret, public) = (folder.0.join("secret"), folder.0.join("public"));
    let made = (Command::new("node").arg(tool("update-key.cjs")))
        .args([&secret, &public])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let feed = signed_as(folder, "0.2.0");
    let hex = fs::read_to_string(&public).unwrap();
    let key = std::array::from_fn(|at| u8::from_str_radix(&hex[at * 2..at * 2 + 2], 16).unwrap());
    (feed, key)
}

/// The feed of another version, with the key [`signed`] made.
fn signed_as(folder: &Folder, version: &str) -> Vec<u8> {
    let (secret, public) = (folder.0.join("secret"), folder.0.join("public"));
    folder.write(
        &format!("out/Clawd-Native-{version}-windows-x64.zip"),
        "for Windows",
    );
    for mac in MACS {
        folder.write(&format!("out/Clawd-Native-{version}-{mac}.zip"), mac);
    }
    folder.write(&format!("notes/{version}.en.md"), "- Something new\r\n");
    folder.write(&format!("notes/{version}.pt-BR.md"), "- Uma novidade é boa");
    let done = (Command::new("node")
        .arg(tool("sign-release.cjs"))
        .arg(version))
    .args([folder.0.join("out"), folder.0.join("notes")])
    .env("UPDATE_SIGNING_KEY", fs::read_to_string(&secret).unwrap())
    .env("UPDATE_PUBLIC_KEY_FILE", &public)
    .output()
    .unwrap();
    assert!(done.status.success(), "{done:?}");
    fs::read(folder.0.join("out/update.json")).unwrap()
}

fn newer(feed: &[u8], key: &[u8; 32]) -> Release {
    read(feed, key, "0.1.9", "windows-x64").unwrap().unwrap()
}

#[test]
fn a_signed_release_is_read_and_only_a_newer_one_counts() {
    let folder = Folder::new("read");
    let (feed, key) = signed(&folder);
    let release = newer(&feed, &key);
    assert_eq!(release.version, "0.2.0");
    assert_eq!(release.notes(Lang::English), "- Something new");
    assert_eq!(release.notes(Lang::Portuguese), "- Uma novidade é boa");
    let package = release.package.unwrap();
    assert_eq!(package.name, "Clawd-Native-0.2.0-windows-x64.zip");
    assert_eq!(package.bytes, 11);
    for current in ["0.2.0", "0.10.0", "1.0.0"] {
        assert_eq!(read(&feed, &key, current, "windows-x64"), Ok(None));
    }
    let elsewhere = read(&feed, &key, "0.1.0", "windows-arm64").unwrap();
    assert_eq!(elsewhere.unwrap().package, None);
}

#[test]
fn each_kind_of_mac_gets_its_own_package_and_0_1_1_the_one_for_both() {
    let folder = Folder::new("macs");
    let (feed, key) = signed(&folder);
    for mac in MACS {
        let release = read(&feed, &key, "0.1.1", mac).unwrap().unwrap();
        let name = format!("Clawd-Native-0.2.0-{mac}.zip");
        assert_eq!(release.package.unwrap().name, name);
    }
    if cfg!(target_os = "macos") {
        assert!(MACS[..2].contains(&updates::here()));
    }
    // The release's page says which file is for whom.
    let page = folder.read("out/notes.md");
    for file in [
        "macos-apple-silicon.dmg",
        "macos-intel.dmg",
        "windows-x64-setup.exe",
    ] {
        assert!(
            page.contains(&format!("Clawd-Native-0.2.0-{file}")),
            "{file}"
        );
    }
}

#[test]
fn a_changed_manifest_or_another_key_is_refused() {
    let folder = Folder::new("forged");
    let (feed, key) = signed(&folder);
    let changed = String::from_utf8(feed.clone())
        .unwrap()
        .replace("0.2.0", "9.9.9");
    for (feed, key) in [
        (changed.as_bytes(), key),
        (&feed[..], updates::key()),
        (br#"{"manifest":"{}"}"#, key),
        (b"<html>", key),
    ] {
        assert!(read(feed, &key, "0.1.0", "windows-x64").is_err());
    }
}

fn feed_url(repository: &str) -> String {
    format!("{repository}/releases/latest/download/update.json")
}

/// `repository` with this release as its latest.
fn publish(web: &mut Web, repository: &str, version: &str, feed: Vec<u8>) {
    let files = format!("{repository}/releases/download/v{version}/");
    let feed_file = format!("{files}update.json");
    let package = format!("{files}Clawd-Native-{version}-windows-x64.zip");
    web.0.insert(
        feed_url(repository),
        Ok(Fetched::Redirect(feed_file.clone())),
    );
    web.0.insert(feed_file, Err(feed));
    web.0.insert(package, Err(b"for Windows".to_vec()));
}

#[test]
fn a_release_is_found_at_either_address() {
    let folder = Folder::new("addresses");
    let (feed, key) = signed(&folder);
    let work = folder.0.join("work");
    let get = |web: &mut Web, current: &str| check(web, &work, &key, current, "windows-x64");
    assert_eq!(
        REPOSITORIES,
        [
            "https://github.com/BirdRa1n/clawd-native",
            "https://github.com/BirdRa1n/ClawdNative",
        ]
    );
    for repository in REPOSITORIES {
        // The other one is not there.
        let mut web = Web(HashMap::new());
        publish(&mut web, repository, "0.2.0", feed.clone());
        let release = get(&mut web, "0.1.0").unwrap().unwrap();
        let file = download(&mut web, &release, &work).unwrap();
        assert_eq!(fs::read(file).unwrap(), b"for Windows");
        assert_eq!(get(&mut web, "0.2.0"), Ok(None));
    }
    assert!(get(&mut Web(HashMap::new()), "0.1.0").is_err());
}

#[test]
fn the_new_address_counts_while_the_old_one_has_an_older_or_a_bad_release() {
    let folder = Folder::new("moved");
    let (feed, key) = signed(&folder);
    let work = folder.0.join("work");
    let [old, new] = REPOSITORIES;
    let mut web = Web(HashMap::new());
    publish(&mut web, new, "0.2.0", feed);
    for left in [signed_as(&folder, "0.1.5"), b"<html>".to_vec()] {
        publish(&mut web, old, "0.1.5", left);
        for current in ["0.1.4", "0.1.5"] {
            let release = check(&mut web, &work, &key, current, "windows-x64");
            let release = release.unwrap().unwrap();
            assert_eq!(release.version, "0.2.0");
            download(&mut web, &release, &work).unwrap();
        }
    }
}

#[test]
fn a_renamed_repository_is_followed_and_no_other_is() {
    let folder = Folder::new("renamed");
    let (feed, key) = signed(&folder);
    let work = folder.0.join("work");
    let [old, new] = REPOSITORIES;
    let mut web = Web(HashMap::new());
    publish(&mut web, new, "0.2.0", feed.clone());
    // As GitHub does for the old name, and only it answers at first.
    let latest = web.0.remove(&feed_url(new)).unwrap();
    let renamed = format!("{new}/releases/latest/download/again.json");
    web.0.insert(renamed.clone(), latest);
    web.0.insert(feed_url(old), Ok(Fetched::Redirect(renamed)));
    let name = "releases/download/v0.2.0/Clawd-Native-0.2.0-windows-x64.zip";
    web.0.insert(
        format!("{old}/{name}"),
        Ok(Fetched::Redirect(format!("{new}/{name}"))),
    );
    let release = check(&mut web, &work, &key, "0.1.0", "windows-x64");
    download(&mut web, &release.unwrap().unwrap(), &work).unwrap();

    for other in [
        "https://github.com/BirdRa1n/ClawdNative-x",
        "https://github.com/someone/ClawdNative",
    ] {
        let mut web = Web(HashMap::new());
        publish(&mut web, other, "0.2.0", feed.clone());
        let to = Ok(Fetched::Redirect(feed_url(other)));
        web.0.insert(feed_url(old), to);
        assert!(check(&mut web, &work, &key, "0.1.0", "windows-x64").is_err());
    }
}

/// Answers by address.
struct Web(HashMap<String, Result<Fetched, Vec<u8>>>);

impl Fetcher for Web {
    fn get(&mut self, url: &str, _: u64, out: &Path) -> Result<Fetched, String> {
        match self.0.get(url) {
            Some(Ok(fetched)) => Ok(fetched.clone()),
            Some(Err(body)) => {
                fs::write(out, body).unwrap();
                Ok(Fetched::Body)
            }
            None => Err(format!("HTTP 404 {url}")),
        }
    }
}

#[test]
fn a_release_is_found_and_its_package_is_exactly_the_signed_one() {
    let folder = Folder::new("web");
    let (feed, key) = signed(&folder);
    let version = "https://github.com/BirdRa1n/clawd-native/releases/download/v0.2.0/";
    let host = "https://release-assets.githubusercontent.com/feed";
    let package = format!("{version}Clawd-Native-0.2.0-windows-x64.zip");
    let to = |url: &str| Ok(Fetched::Redirect(url.into()));
    let mut web = Web(HashMap::from([
        (
            feed_url(REPOSITORIES[0]),
            to(&format!("{version}update.json")),
        ),
        (format!("{version}update.json"), to(host)),
        (host.into(), Err(feed)),
        (package.clone(), Err(b"for Windows".to_vec())),
    ]));
    let work = folder.0.join("work");
    let release = check(&mut web, &work, &key, "0.1.0", "windows-x64");
    let release = release.unwrap().unwrap();
    assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
    let file = download(&mut web, &release, &work).unwrap();
    assert_eq!(fs::read(file).unwrap(), b"for Windows");

    web.0.insert(package, Err(b"for Windowz".to_vec()));
    assert!(download(&mut web, &release, &work).is_err());
    assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
    web.0
        .insert(feed_url(REPOSITORIES[0]), to("https://example.com/feed"));
    assert!(check(&mut web, &work, &key, "0.1.0", "windows-x64").is_err());
}

/// A zip of files that are not compressed: name, Unix mode and contents.
fn zip(files: &[(&str, u32, &str)]) -> Vec<u8> {
    let (mut whole, mut list) = (Vec::new(), Vec::new());
    let half = |to: &mut Vec<u8>, n: usize| to.extend((n as u16).to_le_bytes());
    let word = |to: &mut Vec<u8>, n: usize| to.extend((n as u32).to_le_bytes());
    for (name, mode, text) in files {
        let at = whole.len();
        word(&mut whole, 0x0403_4b50);
        whole.extend([0; 14]);
        word(&mut whole, text.len());
        word(&mut whole, text.len());
        half(&mut whole, name.len());
        half(&mut whole, 0);
        whole.extend(name.bytes().chain(text.bytes()));
        word(&mut list, 0x0201_4b50);
        list.extend([0; 16]);
        word(&mut list, text.len());
        word(&mut list, text.len());
        half(&mut list, name.len());
        list.extend([0; 8]);
        word(&mut list, (*mode as usize) << 16);
        word(&mut list, at);
        list.extend(name.bytes());
    }
    let at = whole.len();
    whole.extend(&list);
    word(&mut whole, 0x0605_4b50);
    whole.extend([0; 4]);
    half(&mut whole, files.len());
    half(&mut whole, files.len());
    word(&mut whole, list.len());
    word(&mut whole, at);
    half(&mut whole, 0);
    whole
}

#[test]
fn a_package_is_unpacked_only_inside_its_folder() {
    let folder = Folder::new("zip");
    let package = folder.0.join("package.zip");
    let to = folder.0.join("staged");
    // As PowerShell writes the names.
    fs::write(
        &package,
        zip(&[("App\\a.txt", 0, "a"), ("App\\b\\c.txt", 0, "c")]),
    )
    .unwrap();
    unpack(&package, &to).unwrap();
    assert_eq!(folder.read("staged/App/b/c.txt"), "c");
    assert!(unpack(&package, &to).is_err(), "over another one");
    fs::remove_dir_all(&to).unwrap();
    for bad in [
        &[("ok", 0, ""), ("../out", 0, "")][..],
        &[("ok", 0, ""), ("a:b", 0, "")],
        &[("link", 0o120_777, "/etc")],
        &[("same", 0, ""), ("SAME", 0, "")],
    ] {
        fs::write(&package, zip(bad)).unwrap();
        assert!(unpack(&package, &to).is_err(), "{bad:?}");
        assert!(!to.exists());
    }
}

fn installed(folder: &Folder) -> Vec<(PathBuf, String)> {
    folder.write("app/program", "old");
    folder.write("app/resources/drawing", "old");
    folder.write("app/resources/gone", "old");
    folder.write("app/owner's", "theirs");
    folder.write("new/program", "new");
    folder.write("new/resources/drawing", "new");
    folder.write("new/added", "new");
    let items = ["resources", "added", "program"];
    items
        .map(|name| (folder.0.join("new").join(name), name.into()))
        .into()
}

#[test]
fn new_files_take_the_place_of_old_ones_and_can_go_back() {
    let folder = Folder::new("swap");
    let items = installed(&folder);
    let app = folder.0.join("app");
    let swap = Swap::start(&items, &app, ".update").unwrap();
    assert_eq!(folder.read("app/program"), "new");
    assert_eq!(folder.read("app/resources/drawing"), "new");
    assert!(!app.join("resources/gone").exists());
    swap.undo().unwrap();
    assert_eq!(folder.read("app/program"), "old");
    assert_eq!(folder.read("app/resources/gone"), "old");
    assert!(!app.join("added").exists() && !app.join(".update").exists());

    Swap::start(&items, &app, ".update").unwrap().finish();
    assert_eq!(folder.read("app/program"), "new");
    assert_eq!(folder.read("app/owner's"), "theirs");
    assert!(!app.join(".update").exists());
}

#[test]
fn a_change_that_fails_leaves_the_old_version() {
    let folder = Folder::new("fails");
    let mut items = installed(&folder);
    let app = folder.0.join("app");
    let same = |folder: &Folder| {
        assert_eq!(folder.read("app/program"), "old");
        assert_eq!(folder.read("app/resources/gone"), "old");
        assert!(!app.join("added").exists() && !app.join(".update").exists());
    };
    // Before the first file moves, and with some already moved.
    items.push((folder.0.join("nowhere"), "x".into()));
    assert!(Swap::start(&items, &app, ".update").is_err());
    same(&folder);
    *items.last_mut().unwrap() = (folder.0.join("new/added"), "added".into());
    items.push((folder.0.join("new/program"), "program".into()));
    // The same name twice: the second time its new file is gone.
    assert!(Swap::start(&items, &app, ".update").is_err());
    same(&folder);
}

#[test]
fn only_the_program_is_taken_away() {
    let folder = Folder::new("remove");
    let app = folder.0.join("app");
    folder.write("app/clawd-native.exe", "program");
    folder.write("app/resources/themes/pebble/idle", "drawing");
    folder.write("app/setup.ps1", "of an older version");
    folder.write("app/notes.txt", "the owner's");
    remove_program(&app).unwrap();
    let left: Vec<_> = fs::read_dir(&app)
        .unwrap()
        .map(|it| it.unwrap().file_name())
        .collect();
    assert_eq!(left, ["notes.txt"]);
    fs::remove_file(app.join("notes.txt")).unwrap();
    remove_program(&app).unwrap();
    assert!(!app.exists(), "an empty folder goes too");
    remove_program(&app).unwrap();
}

#[test]
fn the_program_is_the_last_to_change() {
    let folder = Folder::new("contents");
    let program = folder.write("new/clawd-native.exe", "program");
    folder.write("new/resources/drawing", "drawing");
    let names: Vec<_> = contents(&program)
        .unwrap()
        .into_iter()
        .map(|it| it.1)
        .collect();
    assert_eq!(names, ["resources", "clawd-native.exe"]);
}

#[test]
fn files_change_only_while_no_copy_runs() {
    let folder = Folder::new("lock");
    let first = only_one(&folder.0).unwrap();
    assert!(first.is_some() && only_one(&folder.0).unwrap().is_none());
    drop(first);
    // A process that another test starts has a copy of the lock for a moment.
    assert!(wait_for_end(&folder.0, Duration::from_secs(5)).is_some());
}
