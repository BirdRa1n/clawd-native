//! The official theme catalog: which themes the original's project distributes, where their
//! archives are and what they must hash to. Ported from upstream `official-theme-catalog.js`,
//! `official-theme-download.js` and `official-theme-installer.js`.
//!
//! The catalog is data only. An archive is installed only when its size and SHA-256 are the
//! catalog's, and only pictures, sounds and `theme.json` come out of it: nothing in a theme
//! runs.

use crate::js;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const CATALOG_URL: &str =
    "https://raw.githubusercontent.com/rullerzhou-afk/clawd-themes/main/catalog-v1.json";
pub const REPOSITORY: &str = "rullerzhou-afk/clawd-themes";
pub const SCHEMA_VERSION: i64 = 1;
pub const MAX_CATALOG_BYTES: u64 = 256 * 1024;
const MAX_ENTRIES: usize = 200;
pub const ARCHIVE_MAX_BYTES: u64 = 256 * 1024 * 1024;
const UNPACKED_MAX_BYTES: u64 = 256 * 1024 * 1024;
pub const PREVIEW_MAX_BYTES: u64 = 1024 * 1024;
const PER_ENTRY_MAX_BYTES: u32 = 48 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 256;
pub const MAX_REDIRECTS: usize = 5;
pub const MARKER: &str = ".clawd-official-theme.json";
const REDIRECT_HOSTS: [&str; 3] = [
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
    "github-releases.githubusercontent.com",
];
/// The original's published catalog, for when there is no network and no saved copy.
pub const SNAPSHOT: &str = include_str!("catalog_snapshot.json");

// ── Addresses ──

/// An address split as browsers do, enough for the catalog's rules.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Url {
    pub scheme: String,
    pub credentials: bool,
    pub host: String,
    /// Empty for the scheme's own port.
    pub port: String,
    pub path: String,
    pub query: String,
    pub fragment: String,
}

pub fn parse_url(raw: &str) -> Option<Url> {
    let (scheme, rest) = raw.split_once(':')?;
    let mut letters = scheme.chars();
    let valid = letters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && letters.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    if !valid || raw.contains(|c: char| c.is_ascii_whitespace() || c.is_control()) {
        return None;
    }
    let scheme = scheme.to_lowercase();
    let rest = rest.strip_prefix("//")?;
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (authority, path) = match rest.find('/') {
        Some(at) => rest.split_at(at),
        None => (rest, "/"),
    };
    let (credentials, host_port) = match authority.rsplit_once('@') {
        Some((_, host)) => (true, host),
        None => (false, authority),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((host, port)) if !host.ends_with(']') || host.starts_with('[') => (host, port),
        _ => (host_port, ""),
    };
    if host.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let default = matches!((scheme.as_str(), port), ("https", "443") | ("http", "80"));
    Some(Url {
        credentials,
        host: host.to_lowercase(),
        port: if default {
            String::new()
        } else {
            port.trim_start_matches('0').to_string()
        },
        path: path.to_string(),
        query: query.to_string(),
        fragment: fragment.to_string(),
        scheme,
    })
}

fn https_shape(url: Option<&Url>) -> Result<&Url, String> {
    let url = url
        .filter(|url| url.scheme == "https")
        .ok_or("must be an https: URL")?;
    if url.credentials {
        return Err("must not embed credentials".into());
    }
    if !url.fragment.is_empty() {
        return Err("must not contain a fragment".into());
    }
    if !url.port.is_empty() {
        return Err(format!("must use the default https port, got {}", url.port));
    }
    Ok(url)
}

fn github_url(raw: &Value, field: &str) -> Result<Url, Vec<String>> {
    let parsed = raw.as_str().and_then(parse_url);
    let url = https_shape(parsed.as_ref()).map_err(|error| vec![format!("{field} {error}")])?;
    if url.host != "github.com" {
        return Err(vec![format!(
            "{field} host must be github.com, got {}",
            url.host
        )]);
    }
    Ok(url.clone())
}

fn archive_url(raw: &Value, id: &str, version: &str) -> Vec<String> {
    let url = match github_url(raw, "archive.url") {
        Ok(url) => url,
        Err(errors) => return errors,
    };
    let mut errors = Vec::new();
    let expected =
        format!("{REPOSITORY}/releases/download/{id}-v{version}/{id}-{version}.clawd-theme.zip");
    if !url.query.is_empty() {
        errors.push("archive.url must not contain a query string".into());
    }
    if url.path != format!("/{expected}") {
        errors.push(format!("archive.url path must be {expected}"));
    }
    errors
}

fn notice_url(raw: &Value, id: &str) -> Vec<String> {
    let url = match github_url(raw, "license.noticeUrl") {
        Ok(url) => url,
        Err(errors) => return errors,
    };
    let mut errors = Vec::new();
    if !url.query.is_empty() {
        errors.push("license.noticeUrl must not contain a query string".into());
    }
    let pinned = url
        .path
        .strip_prefix(&format!("/{REPOSITORY}/blob/"))
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(commit, rest)| {
            commit.len() == 40
                && commit
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                && rest == format!("themes/{id}/LICENSE")
        });
    if !pinned {
        errors.push(format!(
            "license.noticeUrl must pin themes/{id}/LICENSE to a 40-character commit in {REPOSITORY}"
        ));
    }
    errors
}

fn preview_url(raw: &Value, id: &str, version: &str) -> Vec<String> {
    let url = match github_url(raw, "preview.url") {
        Ok(url) => url,
        Err(errors) => return errors,
    };
    let mut errors = Vec::new();
    if !url.query.is_empty() {
        errors.push("preview.url must not contain a query string".into());
    }
    let expected =
        format!("/{REPOSITORY}/releases/download/{id}-v{version}/{id}-{version}.preview.webp");
    if url.path != expected {
        errors.push(format!("preview.url path must be {expected}"));
    }
    errors
}

fn showcase_url(raw: &Value, id: &str) -> Vec<String> {
    let parsed = raw.as_str().and_then(parse_url);
    let url = match https_shape(parsed.as_ref()) {
        Ok(url) => url,
        Err(error) => return vec![format!("showcase.url {error}")],
    };
    let mut errors = Vec::new();
    let host = format!("{id}-art.pages.dev");
    if url.host != host {
        errors.push(format!("showcase.url host must be {host}"));
    }
    if url.path != "/progress/" {
        errors.push("showcase.url path must be /progress/".into());
    }
    if !url.query.is_empty() {
        errors.push("showcase.url must not contain a query string".into());
    }
    errors
}

/// Where a download may be sent on to: GitHub's own file hosts only.
pub fn check_redirect(raw: &str) -> Result<Url, String> {
    let parsed = parse_url(raw);
    let url = https_shape(parsed.as_ref()).map_err(|error| format!("redirect url {error}"))?;
    if !REDIRECT_HOSTS.contains(&url.host.as_str()) {
        return Err(format!("unsupported download host {}", url.host));
    }
    Ok(url.clone())
}

// ── Entries ──

fn is_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    (1..=64).contains(&bytes.len())
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && (bytes.iter()).all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// `1.2.3`, strictly.
pub fn parse_version(value: &str) -> Option<[u64; 3]> {
    let parts: Vec<&str> = value.split('.').collect();
    let number = |part: &str| {
        (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<u64>().ok())
            .flatten()
    };
    match parts.as_slice() {
        [a, b, c] => Some([number(a)?, number(b)?, number(c)?]),
        _ => None,
    }
}

pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    Some(parse_version(a)?.cmp(&parse_version(b)?))
}

fn is_sha256(value: &Value) -> bool {
    value.as_str().is_some_and(|text| {
        text.len() == 64
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn whole_in(value: &Value, low: u64, high: u64) -> bool {
    value.as_u64().is_some_and(|n| (low..=high).contains(&n))
        || value
            .as_f64()
            .is_some_and(|n| n.fract() == 0.0 && n >= low as f64 && n <= high as f64)
}

/// Official or community, and who made it.
pub fn attribution(theme: &Value) -> Result<(String, Option<String>), String> {
    let category = match &theme["category"] {
        Value::Null if theme.get("category").is_none() => "official",
        Value::String(text) if text == "official" || text == "community" => text,
        _ => return Err("theme category must be official or community".into()),
    };
    let author = match theme.get("author") {
        None => None,
        Some(Value::String(text))
            if !text.is_empty()
                && text.trim() == text
                && text.chars().count() <= 160
                && !text.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}') =>
        {
            Some(text.clone())
        }
        Some(_) => {
            return Err(
                "theme author must be non-empty plain text of at most 160 characters".into(),
            );
        }
    };
    if category == "community" && author.is_none() {
        return Err("community themes must name their author".into());
    }
    Ok((category.to_string(), author))
}

fn localized(value: &Value, fallback: Value) -> Value {
    match value {
        Value::String(text) if !text.is_empty() => value.clone(),
        Value::Object(map) => {
            let kept: Map<String, Value> = (map.iter())
                .filter(|(_, text)| text.as_str().is_some_and(|t| !t.is_empty()))
                .map(|(lang, text)| (lang.clone(), text.clone()))
                .collect();
            if kept.is_empty() {
                fallback
            } else {
                Value::Object(kept)
            }
        }
        _ => fallback,
    }
}

fn check_entry(entry: &Value) -> Vec<String> {
    let Some(_) = entry.as_object() else {
        return vec!["theme entry must be an object".into()];
    };
    let mut errors = Vec::new();
    if let Err(error) = attribution(entry) {
        errors.push(error);
    }
    let id_value = &entry["id"];
    let id = id_value.as_str().unwrap_or_default();
    let shown = if id_value.is_string() {
        id.to_string()
    } else {
        "undefined".to_string()
    };
    let version_value = &entry["version"];
    let version = version_value.as_str().unwrap_or_default();
    let id_ok = id_value.is_string() && is_id(id);
    let version_ok = version_value.is_string() && parse_version(version).is_some();
    if !id_ok {
        let got = if entry.get("id").is_none() {
            "undefined".into()
        } else {
            id_value.to_string()
        };
        errors.push(format!(
            "theme id must match /^[a-z0-9][a-z0-9-]{{0,63}}$/, got {got}"
        ));
    }
    if !version_ok {
        let got = match entry.get("version") {
            None => "undefined".into(),
            Some(value) => value.to_string(),
        };
        errors.push(format!(
            "theme \"{shown}\" version must match /^\\d+\\.\\d+\\.\\d+$/, got {got}"
        ));
    }
    for key in ["name", "description"] {
        if entry.get(key).is_some_and(|value| !value.is_object()) {
            let words = if key == "name" { "name" } else { "description" };
            errors.push(format!(
                "theme \"{shown}\" {words} must be an object of localized strings"
            ));
        }
    }
    if let Some(min) = entry.get("minAppVersion")
        && min.as_str().and_then(parse_version).is_none()
    {
        errors.push(format!(
            "theme \"{shown}\" minAppVersion must match /^\\d+\\.\\d+\\.\\d+$/"
        ));
    }
    let archive = &entry["archive"];
    if !archive.is_object() {
        errors.push(format!("theme \"{shown}\" archive must be an object"));
    } else {
        if id_value.is_string() && version_ok {
            errors.extend(archive_url(&archive["url"], id, version));
        }
        if !whole_in(&archive["bytes"], 1, ARCHIVE_MAX_BYTES) {
            errors.push(format!(
                "theme \"{shown}\" archive.bytes must be an integer in [1, {ARCHIVE_MAX_BYTES}]"
            ));
        }
        if !whole_in(&archive["unpackedBytes"], 1, UNPACKED_MAX_BYTES) {
            errors.push(format!(
                "theme \"{shown}\" archive.unpackedBytes must be an integer in [1, {UNPACKED_MAX_BYTES}]"
            ));
        }
        if !is_sha256(&archive["sha256"]) {
            errors.push(format!(
                "theme \"{shown}\" archive.sha256 must be 64 lowercase hex characters"
            ));
        }
    }
    if let Some(preview) = entry.get("preview") {
        if !preview.is_object() {
            errors.push(format!("theme \"{shown}\" preview must be an object"));
        } else {
            if id_ok {
                let version = match version_value {
                    Value::String(text) => text.clone(),
                    Value::Null => "undefined".into(),
                    other => other.to_string(),
                };
                errors.extend(
                    (preview_url(&preview["url"], id, &version).into_iter())
                        .map(|error| format!("theme \"{shown}\" {error}")),
                );
            }
            if !whole_in(&preview["bytes"], 1, PREVIEW_MAX_BYTES) {
                errors.push(format!(
                    "theme \"{shown}\" preview.bytes must be an integer in [1, {PREVIEW_MAX_BYTES}]"
                ));
            }
            if !is_sha256(&preview["sha256"]) {
                errors.push(format!(
                    "theme \"{shown}\" preview.sha256 must be 64 lowercase hex characters"
                ));
            }
        }
    }
    if let Some(showcase) = entry.get("showcase") {
        if !showcase.is_object() {
            errors.push(format!("theme \"{shown}\" showcase must be an object"));
        } else if id_ok {
            errors.extend(
                (showcase_url(&showcase["url"], id).into_iter())
                    .map(|error| format!("theme \"{shown}\" {error}")),
            );
        }
    }
    let license = &entry["license"];
    if !license.is_object() {
        errors.push(format!("theme \"{shown}\" license must be an object"));
    } else {
        if !license["spdx"]
            .as_str()
            .is_some_and(|text| !text.is_empty())
        {
            errors.push(format!(
                "theme \"{shown}\" license.spdx must be a non-empty string"
            ));
        }
        if id_ok {
            errors.extend(
                (notice_url(&license["noticeUrl"], id).into_iter())
                    .map(|error| format!("theme \"{shown}\" {error}")),
            );
        }
        let notice = &license["notice"];
        if !notice.is_object() || localized(notice, json!({})) == json!({}) {
            errors.push(format!(
                "theme \"{shown}\" license.notice must be a non-empty localized text object"
            ));
        }
    }
    errors
}

fn normalize_entry(entry: &Value) -> Value {
    let (category, _) = attribution(entry).unwrap_or(("official".into(), None));
    let mut out = json!({
        "id": entry["id"],
        "version": entry["version"],
        "category": category,
    });
    if let Some(author) = entry.get("author") {
        out["author"] = author.clone();
    }
    let archive = &entry["archive"];
    let preview = &entry["preview"];
    let license = &entry["license"];
    let rest = json!({
        "name": localized(&entry["name"], entry["id"].clone()),
        "description": localized(&entry["description"], json!("")),
        "minAppVersion": entry["minAppVersion"].as_str().unwrap_or("0.0.0"),
        "archive": {
            "url": archive["url"], "bytes": archive["bytes"],
            "unpackedBytes": archive["unpackedBytes"], "sha256": archive["sha256"],
        },
        "preview": if preview.is_object() {
            json!({"url": preview["url"], "bytes": preview["bytes"], "sha256": preview["sha256"]})
        } else { Value::Null },
        "showcase": if entry["showcase"].is_object() {
            json!({"url": entry["showcase"]["url"]})
        } else { Value::Null },
        "license": {
            "spdx": license["spdx"].as_str().unwrap_or_default(),
            "noticeUrl": license["noticeUrl"].as_str().unwrap_or_default(),
            "notice": localized(&license["notice"], json!("")),
        },
    });
    for (key, value) in rest.as_object().into_iter().flatten() {
        out[key] = value.clone();
    }
    out
}

/// A catalog's verdict: its problems, and the catalog with only what the app uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    pub errors: Vec<String>,
    /// `{catalogVersion, themes}`, when the document had a list of themes.
    pub catalog: Option<Value>,
}

impl Checked {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }

    /// The catalog only when nothing is wrong with it.
    pub fn valid(self) -> Option<Value> {
        if self.errors.is_empty() {
            self.catalog
        } else {
            None
        }
    }
}

pub fn check_document(document: &Value) -> Checked {
    let Some(map) = document.as_object() else {
        return Checked {
            errors: vec!["catalog must be a JSON object".into()],
            catalog: None,
        };
    };
    let mut errors = Vec::new();
    if map.get("schemaVersion").and_then(Value::as_f64) != Some(SCHEMA_VERSION as f64) {
        errors.push(format!("catalog schemaVersion must be {SCHEMA_VERSION}"));
    }
    let version = &document["catalogVersion"];
    if !version.as_i64().is_some_and(|v| v > 0) {
        errors.push("catalog catalogVersion must be a positive integer".into());
    }
    let Some(themes) = document["themes"].as_array() else {
        errors.push("catalog themes must be an array".into());
        return Checked {
            errors,
            catalog: None,
        };
    };
    if themes.len() > MAX_ENTRIES {
        errors.push(format!(
            "catalog has {} entries; maximum is {MAX_ENTRIES}",
            themes.len()
        ));
    }
    let mut seen = Vec::new();
    let mut normalized = Vec::new();
    for (index, raw) in themes.iter().enumerate() {
        let problems = check_entry(raw);
        if !problems.is_empty() {
            errors.extend(
                problems
                    .into_iter()
                    .map(|p| format!("themes[{index}]: {p}")),
            );
            continue;
        }
        let id = raw["id"].as_str().unwrap_or_default().to_string();
        if seen.contains(&id) {
            errors.push(format!("themes[{index}]: duplicate theme id {id}"));
            continue;
        }
        seen.push(id);
        normalized.push(normalize_entry(raw));
    }
    Checked {
        errors,
        catalog: Some(json!({"catalogVersion": version, "themes": normalized})),
    }
}

pub fn parse_text(text: &str) -> Checked {
    match serde_json::from_str::<Value>(text) {
        Ok(document) => check_document(&document),
        Err(error) => Checked {
            errors: vec![format!("catalog is not valid JSON: {error}")],
            catalog: None,
        },
    }
}

/// The built-in copy, checked like a downloaded one.
pub fn snapshot() -> Option<Value> {
    parse_text(SNAPSHOT).valid()
}

/// A catalog may say the same version again, never an older one.
pub fn regression(next: i64, last_known_good: Option<i64>) -> bool {
    last_known_good.is_some_and(|last| next < last)
}

// ── The saved copy ──

fn cache_path(data: &Path) -> PathBuf {
    data.join("official-theme").join("catalog-v1.json")
}

/// The last catalog that passed, or `None`; a broken or altered copy is deleted.
pub fn read_cache(data: &Path) -> Option<Value> {
    let path = cache_path(data);
    let text = fs::read_to_string(&path).ok()?;
    let discard = || {
        let _ = fs::remove_file(&path);
        None
    };
    let Ok(document) = serde_json::from_str::<Value>(&text) else {
        return discard();
    };
    let Some(inner) = document["catalog"].as_object() else {
        return discard();
    };
    let mut full = inner.clone();
    full.insert("schemaVersion".into(), json!(SCHEMA_VERSION));
    // The saved themes are already normalized, with `null` for a missing preview or showcase.
    // Upstream checks them as if they were new and so throws away any copy with one; here
    // the `null`s are taken as missing.
    for theme in full
        .get_mut("themes")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(theme) = theme.as_object_mut() {
            theme
                .retain(|key, value| !(value.is_null() && (key == "preview" || key == "showcase")));
        }
    }
    let Some(catalog) = check_document(&Value::Object(full)).valid() else {
        return discard();
    };
    if document["schemaVersion"] != SCHEMA_VERSION
        || document["catalogVersion"] != catalog["catalogVersion"]
    {
        return discard();
    }
    let mut out = catalog;
    out["cachedAt"] = document["cachedAt"]
        .as_str()
        .map_or(Value::Null, |at| json!(at));
    Some(out)
}

pub fn write_cache(data: &Path, catalog: &Value, now_iso: &str) -> bool {
    let path = cache_path(data);
    let document = json!({
        "schemaVersion": SCHEMA_VERSION,
        "catalogVersion": catalog["catalogVersion"],
        "cachedAt": now_iso,
        "catalog": {
            "schemaVersion": SCHEMA_VERSION,
            "catalogVersion": catalog["catalogVersion"],
            "themes": catalog["themes"],
        },
    });
    let text = serde_json::to_string_pretty(&document).unwrap_or_default();
    path.parent()
        .is_some_and(|dir| fs::create_dir_all(dir).is_ok())
        && js::write_private(&path, text.as_bytes()).is_ok()
}

// ── States ──

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub version: String,
    pub repair_required: bool,
}

/// `available`, `installed`, `update-available`, `update-app`, `repair-required` or `error`.
pub fn state(entry: Option<&Value>, installed: Option<&Installed>, app_version: &str) -> Value {
    let Some(entry) = entry else {
        let state = if installed.is_some() {
            "repair-required"
        } else {
            "error"
        };
        return json!({"state": state, "reason": "not-in-catalog"});
    };
    let min = entry["minAppVersion"].as_str().unwrap_or("0.0.0");
    if !compare_versions(app_version, min).is_some_and(|order| order != Ordering::Less) {
        return json!({"state": "update-app", "reason": "min-app-version"});
    }
    let Some(installed) = installed else {
        return json!({"state": "available"});
    };
    if installed.repair_required {
        return json!({"state": "repair-required"});
    }
    let version = entry["version"].as_str().unwrap_or_default();
    let state = match compare_versions(&installed.version, version) {
        Some(Ordering::Less) => "update-available",
        _ => "installed",
    };
    json!({"state": state, "installedVersion": installed.version})
}

/// Whether the art may be used outside Clawd on Desk itself: a licence written for one theme
/// (`LicenseRef-…`) keeps every right not named in it, and these allow only the original app.
pub fn may_be_used_here(entry: &Value) -> bool {
    (entry["license"]["spdx"].as_str())
        .is_some_and(|spdx| !spdx.is_empty() && !spdx.starts_with("LicenseRef-"))
}

// ── Markers ──

fn is_timestamp(value: &str) -> bool {
    // `2026-01-02T03:04:05.000Z`, with or without the fraction.
    let bytes = value.as_bytes();
    let digits = |range: std::ops::Range<usize>| {
        bytes
            .get(range)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    };
    bytes.len() >= 20
        && digits(0..4)
        && bytes[4] == b'-'
        && digits(5..7)
        && bytes[7] == b'-'
        && digits(8..10)
        && bytes[10] == b'T'
        && digits(11..13)
        && bytes[13] == b':'
        && digits(14..16)
        && bytes[16] == b':'
        && digits(17..19)
        && bytes.last() == Some(&b'Z')
        && (bytes.len() == 20 || (bytes[19] == b'.' && digits(20..bytes.len() - 1)))
}

/// The marker with only its known fields, or `None` when it does not make the folder an
/// official theme.
pub fn normalize_marker(value: &Value) -> Option<Value> {
    let ok = value["schemaVersion"] == 1
        && value["managedBy"] == "clawd"
        && value["kind"] == "official-theme"
        && value["id"].as_str().is_some_and(is_id)
        && value["version"].as_str().and_then(parse_version).is_some()
        && is_sha256(&value["archiveSha256"])
        && value["sourceRepository"] == REPOSITORY
        && value["installedAt"].as_str().is_some_and(is_timestamp);
    if !ok || attribution(value).is_err() {
        return None;
    }
    let mut out = json!({
        "schemaVersion": 1,
        "managedBy": "clawd",
        "kind": "official-theme",
        "id": value["id"],
        "version": value["version"],
        "archiveSha256": value["archiveSha256"],
        "sourceRepository": REPOSITORY,
        "installedAt": value["installedAt"],
    });
    for key in ["category", "author"] {
        if let Some(field) = value.get(key) {
            out[key] = field.clone();
        }
    }
    Some(out)
}

/// Only from a plain file: a link is not trusted.
pub fn read_marker(theme_dir: &Path) -> Option<Value> {
    let path = theme_dir.join(MARKER);
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() {
        return None;
    }
    normalize_marker(&js::read_json(&path)?)
}

/// The official themes in a folder, by ID.
pub fn installed(themes: &Path) -> Vec<(String, Installed)> {
    let mut found: Vec<(String, Installed)> = fs::read_dir(themes)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let marker = read_marker(&entry.path())?;
            let id = marker["id"].as_str()?.to_string();
            let name = entry.file_name().to_string_lossy().into_owned();
            let repair_required = name != id || theme::read(&entry.path()).is_err();
            let version = marker["version"].as_str()?.to_string();
            Some((
                id,
                Installed {
                    version,
                    repair_required,
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

// ── Downloads ──

/// What a request got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetched {
    /// The body is in the file, at most the bytes asked for.
    Body,
    /// Sent on to another address, which is not followed by the fetcher.
    Redirect(String),
}

/// The network, given by the app: `curl` there, files in tests.
pub trait Fetcher {
    /// Gets `url` into `out`, following no redirect and refusing more than `max_bytes`.
    fn get(&mut self, url: &str, max_bytes: u64, out: &Path) -> Result<Fetched, String>;
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(js::hex(&hasher.finalize()))
}

/// Downloads a catalog entry's archive into `dir/<id>-<version>.part`, following only GitHub's
/// redirects, and keeps it only when its size and SHA-256 are the catalog's.
pub fn download(fetcher: &mut dyn Fetcher, entry: &Value, dir: &Path) -> Result<PathBuf, String> {
    let id = entry["id"].as_str().ok_or("catalog entry has no id")?;
    let version = entry["version"]
        .as_str()
        .ok_or("catalog entry has no version")?;
    let bytes = entry["archive"]["bytes"]
        .as_u64()
        .ok_or("catalog entry has no size")?;
    let sha = entry["archive"]["sha256"]
        .as_str()
        .ok_or("catalog entry has no hash")?;
    let first = entry["archive"]["url"].as_str().unwrap_or_default();
    if !archive_url(&json!(first), id, version).is_empty() {
        return Err("catalog entry has no valid archive url".into());
    }
    fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let part = dir.join(format!("{id}-{version}.{}.part", js::random_hex(4)));
    let result = (|| {
        let mut url = first.to_string();
        for _ in 0..=MAX_REDIRECTS {
            match fetcher.get(&url, bytes, &part)? {
                Fetched::Body => return verify(&part, bytes, sha),
                Fetched::Redirect(next) => {
                    check_redirect(&next)?;
                    url = next;
                }
            }
        }
        Err(format!("download exceeded {MAX_REDIRECTS} redirects"))
    })();
    match result {
        Ok(()) => Ok(part),
        Err(error) => {
            let _ = fs::remove_file(&part);
            Err(error)
        }
    }
}

/// The archive is exactly the one the catalog names.
pub fn verify(archive: &Path, bytes: u64, sha256: &str) -> Result<(), String> {
    let size = fs::metadata(archive)
        .map_err(|error| error.to_string())?
        .len();
    if size != bytes {
        return Err(format!("archive is {size} bytes, the catalog says {bytes}"));
    }
    if sha256_file(archive)? != sha256 {
        return Err("archive SHA-256 does not match the catalog".into());
    }
    Ok(())
}

// ── Installing ──

/// Where an archive entry goes inside the theme, as upstream `resolveArchiveEntryPath`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryPath {
    pub directory: bool,
    pub relative: String,
    pub top: bool,
}

pub fn entry_path(raw: &str, id: &str) -> Result<EntryPath, String> {
    if raw.is_empty() {
        return Err("empty entry name".into());
    }
    if raw.contains('\\') {
        return Err("backslash path separator is not allowed".into());
    }
    if raw.contains('\0') {
        return Err("NUL byte in entry name".into());
    }
    let drive = raw.as_bytes();
    if raw.starts_with('/')
        || (drive.len() >= 2 && drive[0].is_ascii_alphabetic() && drive[1] == b':')
    {
        return Err("absolute path is not allowed".into());
    }
    let directory = raw.ends_with('/');
    let mut parts: Vec<&str> = raw.split('/').collect();
    if directory {
        parts.pop();
    }
    if parts.is_empty() {
        return Err("empty entry path".into());
    }
    if parts
        .iter()
        .any(|part| part.is_empty() || *part == "." || *part == "..")
    {
        return Err("path traversal or empty segment is not allowed".into());
    }
    if parts[0] != id {
        return Err(format!(
            "entry is outside the top-level \"{id}/\" directory"
        ));
    }
    Ok(EntryPath {
        directory,
        relative: parts[1..].join("/"),
        top: parts.len() == 1,
    })
}

const S_IFMT: u16 = 0o170_000;
const S_IFDIR: u16 = 0o040_000;
const S_IFREG: u16 = 0o100_000;

/// Installs a downloaded archive as `themes/<id>/`. The archive must be the catalog's, every
/// entry a plain file or folder under one `<id>/` folder, and the theme must read; an installed
/// copy is replaced only if it is an official theme too. A refusal leaves nothing behind.
pub fn install(archive: &Path, entry: &Value, themes: &Path, now_iso: &str) -> Result<(), String> {
    let id = entry["id"]
        .as_str()
        .filter(|id| is_id(id))
        .ok_or("invalid theme id")?;
    let version = entry["version"].as_str().ok_or("invalid theme version")?;
    let sha = entry["archive"]["sha256"].as_str().unwrap_or_default();
    let declared = entry["archive"]["bytes"].as_u64().unwrap_or(0);
    verify(archive, declared, sha)?;
    let unpacked_max = entry["archive"]["unpackedBytes"]
        .as_u64()
        .unwrap_or(0)
        .min(UNPACKED_MAX_BYTES);
    let target = themes.join(id);
    if fs::symlink_metadata(&target).is_ok() && read_marker(&target).is_none_or(|m| m["id"] != id) {
        return Err(format!(
            "theme directory already exists and is not an official theme: {id}"
        ));
    }
    let bytes = fs::read(archive).map_err(|error| error.to_string())?;
    let files = theme::zip_files(&bytes)?;
    if files.len() > MAX_ZIP_ENTRIES {
        return Err(format!("archive exceeds {MAX_ZIP_ENTRIES} entries"));
    }
    fs::create_dir_all(themes).map_err(|error| error.to_string())?;
    let staging = themes.join(format!(".official-{id}-{}", js::random_hex(6)));
    let result = (|| -> Result<(), String> {
        fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
        let mut seen = Vec::new();
        let mut total = 0u64;
        for file in &files {
            let place = entry_path(&file.raw, id)
                .map_err(|reason| format!("invalid archive entry \"{}\": {reason}", file.raw))?;
            if !place.directory && place.relative.is_empty() {
                return Err(format!(
                    "archive entry \"{}\" must be the top-level directory",
                    file.raw
                ));
            }
            let kind = file.mode & S_IFMT;
            if kind == 0 {
                return Err(format!(
                    "archive entry \"{}\" has no explicit Unix file mode",
                    file.raw
                ));
            }
            if place.directory && kind != S_IFDIR {
                return Err(format!(
                    "archive entry \"{}\" is marked as a directory but carries a non-directory mode",
                    file.raw
                ));
            }
            if !place.directory && kind != S_IFREG {
                return Err(format!(
                    "archive entry \"{}\" is not a regular file",
                    file.raw
                ));
            }
            let key = place.relative.to_lowercase();
            if seen.contains(&key) {
                return Err(format!(
                    "duplicate or case-colliding archive entry \"{}\"",
                    file.raw
                ));
            }
            seen.push(key);
            if place.top {
                continue;
            }
            if place.relative == MARKER {
                return Err("archive must not carry its own marker".into());
            }
            let destination = staging.join(&place.relative);
            if place.directory {
                fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
                continue;
            }
            if file.size > PER_ENTRY_MAX_BYTES {
                return Err(format!(
                    "archive entry \"{}\" exceeds {PER_ENTRY_MAX_BYTES} bytes",
                    file.raw
                ));
            }
            total += u64::from(file.size);
            if total > unpacked_max {
                return Err(format!("archive exceeds {unpacked_max} unpacked bytes"));
            }
            let data = theme::zip_read(&bytes, &file.name, PER_ENTRY_MAX_BYTES)?;
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            fs::write(&destination, data).map_err(|error| error.to_string())?;
        }
        theme::read(&staging)
            .map_err(|error| format!("staged theme failed validation: {error}"))?;
        let (category, author) = attribution(entry)?;
        let mut marker = json!({
            "schemaVersion": 1,
            "managedBy": "clawd",
            "kind": "official-theme",
            "id": id,
            "version": version,
            "archiveSha256": sha,
            "sourceRepository": REPOSITORY,
            "installedAt": now_iso,
            "category": category,
        });
        if let Some(author) = author {
            marker["author"] = json!(author);
        }
        let marker = normalize_marker(&marker)
            .ok_or("refusing to write an invalid official theme marker")?;
        let text = serde_json::to_string_pretty(&marker).unwrap_or_default();
        fs::write(staging.join(MARKER), text).map_err(|error| error.to_string())?;
        let old = themes.join(format!(".official-old-{id}-{}", js::random_hex(6)));
        if target.exists() {
            fs::rename(&target, &old).map_err(|error| error.to_string())?;
        }
        if let Err(error) = fs::rename(&staging, &target) {
            let _ = fs::rename(&old, &target);
            return Err(format!("could not commit theme directory: {error}"));
        }
        let _ = fs::remove_dir_all(&old);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Removes an official theme; any other folder is left alone.
pub fn uninstall(themes: &Path, id: &str) -> Result<(), String> {
    let dir = themes.join(id);
    if !is_id(id) || read_marker(&dir).is_none_or(|marker| marker["id"] != id) {
        return Err(format!("{id} is not an installed official theme"));
    }
    fs::remove_dir_all(dir).map_err(|error| error.to_string())
}
