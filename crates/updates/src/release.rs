//! What a release says of itself, and getting its files.

use ed25519_dalek::{Signature, VerifyingKey};
use extras::catalog::{self, Fetched, Fetcher, MAX_REDIRECTS};
use serde_json::Value;
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

/// Where releases are: the repository as it is called now, and the name it is going to have.
/// Whichever has the newest version counts, and one may send on to the other, as GitHub does for
/// a repository that got another name. The signature is what is trusted, not the address.
pub const REPOSITORIES: [&str; 2] = [
    "https://github.com/BirdRa1n/clawd-native",
    "https://github.com/BirdRa1n/ClawdNative",
];
/// Of the latest release that is neither a draft nor a pre-release.
const FEED: &str = "releases/latest/download/update.json";
pub const RELEASES_PAGE: &str = "https://github.com/BirdRa1n/clawd-native/releases";
pub const MAX_FEED_BYTES: u64 = 64 * 1024;
const MAX_PACKAGE_BYTES: u64 = 256 * 1024 * 1024;
/// So that the signature of another kind of file never passes for a release's.
const APP: &str = "clawd-native";
const SCHEMA: i64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    English,
    Portuguese,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

/// A version newer than the one that runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    english: String,
    portuguese: String,
    /// `None` when the release has nothing for this kind of computer.
    pub package: Option<Package>,
    /// Which of [`REPOSITORIES`] has it.
    repository: &'static str,
}

impl Release {
    pub fn notes(&self, lang: Lang) -> &str {
        match lang {
            Lang::Portuguese if !self.portuguese.is_empty() => &self.portuguese,
            _ => &self.english,
        }
    }
}

/// The public half of the key that signs releases.
pub fn key() -> [u8; 32] {
    from_hex(include_str!("public_key.txt").trim()).expect("the key is 64 hexadecimal digits")
}

/// The kind of computer this program was built for, as the manifest names it.
pub fn here() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x64",
        ("windows", "aarch64") => "windows-arm64",
        // Versions up to 0.1.1 ask for "macos-universal".
        ("macos", "aarch64") => "macos-apple-silicon",
        ("macos", _) => "macos-intel",
        _ => "other",
    }
}

fn from_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != N * 2 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut bytes = [0; N];
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[at * 2..at * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

/// The release in `feed`, or `None` when it is not newer than `current`.
pub fn read(
    feed: &[u8],
    key: &[u8; 32],
    current: &str,
    platform: &str,
) -> Result<Option<Release>, String> {
    let outer: Value = serde_json::from_slice(feed).map_err(|_| "update.json is not JSON")?;
    let text = outer["manifest"].as_str().ok_or("no manifest")?;
    let signature = outer["signature"].as_str().and_then(from_hex::<64>);
    let signature = Signature::from_bytes(&signature.ok_or("no signature")?);
    VerifyingKey::from_bytes(key)
        .and_then(|key| key.verify_strict(text.as_bytes(), &signature))
        .map_err(|_| "the release is not signed by this app's key")?;

    let manifest: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if manifest["app"] != APP || manifest["schema"] != SCHEMA {
        return Err("the manifest is of another kind".into());
    }
    let version = manifest["version"].as_str().unwrap_or_default();
    match catalog::compare_versions(version, current) {
        Some(Ordering::Greater) => {}
        Some(_) => return Ok(None),
        None => return Err(format!("versions {version:?} and {current:?}")),
    }
    let notes = |lang: &str| {
        let text = manifest["notes"][lang].as_str().unwrap_or_default();
        text.trim().to_owned()
    };
    let package = match &manifest["packages"][platform] {
        Value::Null => None,
        found => Some(package(found)?),
    };
    Ok(Some(Release {
        version: version.to_owned(),
        english: notes("en"),
        portuguese: notes("pt-BR"),
        package,
        repository: REPOSITORIES[0],
    }))
}

fn package(found: &Value) -> Result<Package, String> {
    let name = found["name"].as_str().unwrap_or_default();
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._".contains(&byte);
    if name.is_empty() || name.starts_with('.') || !name.bytes().all(plain) {
        return Err("the package has no valid name".into());
    }
    let bytes = found["bytes"].as_u64().unwrap_or(0);
    if !(1..=MAX_PACKAGE_BYTES).contains(&bytes) {
        return Err("the package has no valid size".into());
    }
    let sha256 = found["sha256"].as_str().unwrap_or_default();
    if from_hex::<32>(sha256).is_none() {
        return Err("the package has no valid hash".into());
    }
    Ok(Package {
        name: name.to_owned(),
        bytes,
        sha256: sha256.to_lowercase(),
    })
}

/// Asks every one of [`REPOSITORIES`] for its latest release and gives the newest. One that has
/// none, or cannot be read, is a problem only when no other answers. `folder` holds the files only
/// while they are read.
pub fn check(
    fetcher: &mut dyn Fetcher,
    folder: &Path,
    key: &[u8; 32],
    current: &str,
    platform: &str,
) -> Result<Option<Release>, String> {
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let (mut newest, mut answered, mut problem) = (None::<Release>, false, None);
    for repository in REPOSITORIES {
        let least = newest.as_ref().map_or(current, |it| &it.version).to_owned();
        match latest(fetcher, repository, folder, key, &least, platform) {
            Ok(found) => {
                answered = true;
                newest = found.or(newest);
            }
            Err(error) => problem = problem.or(Some(error)),
        }
    }
    match problem {
        Some(problem) if !answered => Err(problem),
        _ => Ok(newest),
    }
}

fn latest(
    fetcher: &mut dyn Fetcher,
    repository: &'static str,
    folder: &Path,
    key: &[u8; 32],
    current: &str,
    platform: &str,
) -> Result<Option<Release>, String> {
    let file = folder.join(format!("update.{}.part", extras::js::random_hex(4)));
    let url = format!("{repository}/{FEED}");
    let feed = follow(fetcher, &url, MAX_FEED_BYTES, &file)
        .and_then(|()| fs::read(&file).map_err(|error| error.to_string()));
    let _ = fs::remove_file(&file);
    let release = read(&feed?, key, current, platform)?;
    Ok(release.map(|release| Release {
        repository,
        ..release
    }))
}

/// The release's package in `folder`, kept only when it is exactly the signed one.
pub fn download(
    fetcher: &mut dyn Fetcher,
    release: &Release,
    folder: &Path,
) -> Result<PathBuf, String> {
    let package = (release.package.as_ref()).ok_or("nothing for this computer")?;
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let file = folder.join(&package.name);
    let url = format!(
        "{}/releases/download/v{}/{}",
        release.repository, release.version, package.name
    );
    let result = follow(fetcher, &url, package.bytes, &file).and_then(|()| {
        catalog::verify(&file, package.bytes, &package.sha256)
            .map_err(|_| "the download is not the signed package".to_owned())
    });
    match result {
        Ok(()) => Ok(file),
        Err(problem) => {
            let _ = fs::remove_file(&file);
            Err(problem)
        }
    }
}

fn follow(
    fetcher: &mut dyn Fetcher,
    first: &str,
    max_bytes: u64,
    out: &Path,
) -> Result<(), String> {
    let mut url = first.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        match fetcher.get(&url, max_bytes, out)? {
            Fetched::Body => return Ok(()),
            Fetched::Redirect(next) => {
                // `latest` leads to a version, and that to GitHub's file hosts.
                let own = |it: &&str| {
                    next.strip_prefix(*it)
                        .is_some_and(|rest| rest.starts_with("/releases/"))
                };
                if !REPOSITORIES.iter().any(own) {
                    catalog::check_redirect(&next)?;
                }
                url = next;
            }
        }
    }
    Err("too many redirects".into())
}
