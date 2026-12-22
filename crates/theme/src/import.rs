//! Importing a theme from a `.zip` into the themes folder, with the checks of upstream
//! `settings-theme-importer.js` and its zip reader in `codex-pet-importer.js`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_ZIP_BYTES: u64 = 80 * 1024 * 1024;
const MAX_ENTRY_BYTES: u32 = 40 * 1024 * 1024;
const MAX_UNZIPPED_BYTES: u64 = 160 * 1024 * 1024;
const MAX_THEME_JSON_BYTES: u32 = 512 * 1024;
/// The original's built-in themes and ours.
const RESERVED: [&str; 8] = [
    "clawd",
    "calico",
    "cloudling",
    "hash-sage",
    "whale-chan",
    "template",
    "pebble",
    "pebble-dots",
];
/// The original marks the themes it installs itself with this file.
const OFFICIAL_MARKER: &str = ".clawd-official-theme.json";

/// A theme now in the themes folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    /// Its folder.
    pub id: String,
    pub name: String,
}

struct Entry {
    name: String,
    directory: bool,
    /// Unix file type and permissions, from the external attributes.
    mode: u16,
    /// As written in the zip.
    raw: String,
    method: u16,
    compressed: u32,
    size: u32,
    offset: u32,
}

/// A file of a zip: its checked name, and whether it is a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipFile {
    pub name: String,
    pub directory: bool,
    pub size: u32,
    /// Unix file type and permissions, 0 when the zip does not say.
    pub mode: u16,
    /// The name as written in the zip, before `name` was made portable.
    pub raw: String,
}

/// The files in a zip, with the same checks as for themes: no absolute or `..` names, no
/// encryption, no zip64.
pub fn zip_files(bytes: &[u8]) -> Result<Vec<ZipFile>, String> {
    Ok(read_entries(bytes)?
        .into_iter()
        .map(|entry| ZipFile {
            name: entry.name,
            directory: entry.directory,
            size: entry.size,
            mode: entry.mode,
            raw: entry.raw,
        })
        .collect())
}

/// One file of a zip, refused if it is larger than `max` bytes.
pub fn zip_read(bytes: &[u8], name: &str, max: u32) -> Result<Vec<u8>, String> {
    let entries = read_entries(bytes)?;
    let entry = (entries.iter())
        .find(|entry| !entry.directory && entry.name == name)
        .ok_or_else(|| format!("zip package is missing {name}"))?;
    if entry.size > max {
        return Err(format!("{name} exceeds {max} bytes"));
    }
    extract(bytes, entry)
}

/// Unpacks the theme in `zip` into `themes/<id>/`, named after its one top-level folder or the
/// zip itself. Everything is checked before it lands there, and a refusal leaves nothing behind.
pub fn import_zip(zip: &Path, themes: &Path) -> Result<Imported, String> {
    let meta = fs::metadata(zip).map_err(|error| error.to_string())?;
    if !meta.is_file() {
        return Err("selected theme package is not a file".into());
    }
    if meta.len() > MAX_ZIP_BYTES {
        return Err(format!("theme zip exceeds {MAX_ZIP_BYTES} bytes"));
    }
    let bytes = fs::read(zip).map_err(|error| error.to_string())?;
    let entries = read_entries(&bytes)?;
    let (prefix, folder, theme_json) = choose_root(&entries)?;
    refuse_marked_or_unsafe(&entries, &prefix)?;
    if theme_json.size > MAX_THEME_JSON_BYTES {
        return Err(format!("theme.json exceeds {MAX_THEME_JSON_BYTES} bytes"));
    }
    let fallback = zip
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let id = sanitize(if folder.is_empty() { fallback } else { &folder });
    if id.is_empty() {
        return Err("could not derive a theme folder name from the package".into());
    }
    if reserved_device(&id) {
        return Err(format!(
            "theme id \"{id}\" is a reserved Windows device name"
        ));
    }
    if RESERVED.contains(&id.to_lowercase().as_str()) {
        return Err(format!("theme id \"{id}\" is reserved"));
    }
    fs::create_dir_all(themes).map_err(|error| error.to_string())?;
    let target = themes.join(&id);
    if target.exists() {
        return Err(format!("theme \"{id}\" already exists"));
    }
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    // Hidden, so the theme list never shows it half done.
    let staging = themes.join(format!(".{id}.importing-{}-{millis}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
    let result = unpack(&bytes, &entries, &prefix, &staging).and_then(|()| {
        let theme = crate::read(&staging)?;
        if target.exists() {
            return Err(format!("theme \"{id}\" already exists"));
        }
        fs::rename(&staging, &target).map_err(|error| error.to_string())?;
        Ok(Imported {
            id: id.clone(),
            name: theme.name,
        })
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

fn unpack(bytes: &[u8], entries: &[Entry], prefix: &str, staging: &Path) -> Result<(), String> {
    let mut total = 0u64;
    let mut seen = HashSet::new();
    for entry in entries {
        let in_root = prefix.is_empty() || entry.name.starts_with(prefix);
        if entry.directory || !in_root {
            continue;
        }
        let relative = &entry.name[prefix.len()..];
        if relative.is_empty() {
            continue;
        }
        let target = safe_target(staging, relative)?;
        if !seen.insert(portable_key(relative)) {
            return Err(format!("duplicate theme zip entry: {relative}"));
        }
        total += u64::from(entry.size);
        if total > MAX_UNZIPPED_BYTES {
            return Err(format!(
                "theme zip unpacks above {MAX_UNZIPPED_BYTES} bytes"
            ));
        }
        let contents = extract(bytes, entry)?;
        let parent = target.parent().unwrap_or(staging);
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        fs::write(&target, contents).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, String> {
    let end = at.checked_add(2).filter(|end| *end <= bytes.len());
    end.map(|end| u16::from_le_bytes([bytes[at], bytes[end - 1]]))
        .ok_or_else(|| "zip data is out of bounds".into())
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    let slice = at.checked_add(4).and_then(|end| bytes.get(at..end));
    slice
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| "zip data is out of bounds".into())
}

fn read_entries(bytes: &[u8]) -> Result<Vec<Entry>, String> {
    let missing = || "invalid zip package: missing central directory".to_string();
    let last = bytes.len().checked_sub(22).ok_or_else(missing)?;
    let first = bytes.len().saturating_sub(0xffff + 22);
    let end = (first..=last)
        .rev()
        .find(|at| u32_at(bytes, *at).is_ok_and(|sig| sig == 0x0605_4b50))
        .ok_or_else(missing)?;
    let count = u16_at(bytes, end + 10)?;
    let size = u32_at(bytes, end + 12)? as usize;
    let mut at = u32_at(bytes, end + 16)? as usize;
    if at + size > bytes.len() {
        return Err("zip central directory is out of bounds".into());
    }
    let mut entries = Vec::new();
    for _ in 0..count {
        if u32_at(bytes, at)? != 0x0201_4b50 {
            return Err("invalid zip central directory".into());
        }
        let flags = u16_at(bytes, at + 8)?;
        let method = u16_at(bytes, at + 10)?;
        let compressed = u32_at(bytes, at + 20)?;
        let size = u32_at(bytes, at + 24)?;
        let name_length = usize::from(u16_at(bytes, at + 28)?);
        let extra = usize::from(u16_at(bytes, at + 30)?);
        let comment = usize::from(u16_at(bytes, at + 32)?);
        let external = u32_at(bytes, at + 38)?;
        let offset = u32_at(bytes, at + 42)?;
        let raw = bytes
            .get(at + 46..at + 46 + name_length)
            .ok_or("zip data is out of bounds")?;
        let raw = String::from_utf8_lossy(raw).into_owned();
        let name = normalize_name(&raw)?;
        if flags & 1 != 0 {
            return Err(format!("encrypted zip entries are not supported: {name}"));
        }
        if [compressed, size, offset].contains(&u32::MAX) {
            return Err("zip64 packages are not supported".into());
        }
        entries.push(Entry {
            directory: name.ends_with('/'),
            mode: (external >> 16) as u16,
            raw,
            name,
            method,
            compressed,
            size,
            offset,
        });
        at += 46 + name_length + extra + comment;
    }
    Ok(entries)
}

/// Forward slashes, no leading ones, and no empty, `.` or `..` parts.
fn normalize_name(name: &str) -> Result<String, String> {
    let normalized = name.replace('\\', "/");
    let normalized = normalized.trim_start_matches('/');
    if normalized.is_empty() {
        return Err("zip entry has an empty name".into());
    }
    let drive = normalized.as_bytes();
    if drive.len() >= 3 && drive[0].is_ascii_alphabetic() && drive[1] == b':' && drive[2] == b'/' {
        return Err(format!("zip entry uses an absolute path: {name}"));
    }
    let body = normalized.strip_suffix('/').unwrap_or(normalized);
    let bad = |part: &str| part.is_empty() || part == "." || part == "..";
    if body.split('/').any(bad) {
        return Err(format!("unsafe zip entry path: {name}"));
    }
    Ok(normalized.to_string())
}

fn parts(name: &str) -> Vec<&str> {
    name.split('/').filter(|part| !part.is_empty()).collect()
}

/// `theme.json` at the root or in one top-level folder, once.
fn choose_root(entries: &[Entry]) -> Result<(String, String, &Entry), String> {
    let found: Vec<&Entry> = (entries.iter())
        .filter(|entry| {
            let parts = parts(&entry.name);
            !entry.directory && parts.last() == Some(&"theme.json") && parts.len() <= 2
        })
        .collect();
    let [theme_json] = found[..] else {
        return Err(
            "theme zip must contain exactly one theme.json at the root or inside one top-level folder"
                .into(),
        );
    };
    let parts = parts(&theme_json.name);
    let folder = if parts.len() == 2 {
        parts[0].to_string()
    } else {
        String::new()
    };
    let prefix = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    Ok((prefix, folder, theme_json))
}

fn unsafe_character(part: &str) -> bool {
    part.chars()
        .any(|c| "<>:\"|?*".contains(c) || u32::from(c) < 0x20)
}

/// The name as Windows and case-insensitive disks see it.
fn portable(part: &str) -> String {
    part.trim_end_matches(['.', ' ']).to_lowercase()
}

fn portable_key(relative: &str) -> String {
    parts(relative)
        .iter()
        .map(|part| portable(part))
        .collect::<Vec<_>>()
        .join("/")
}

fn reserved_device(part: &str) -> bool {
    let whole = portable(part);
    let stem = portable(whole.split('.').next().unwrap_or_default());
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix).is_some_and(|rest| {
            let mut chars = rest.chars();
            matches!(
                (chars.next(), chars.next()),
                (Some('1'..='9' | '¹' | '²' | '³'), None)
            )
        })
    };
    matches!(
        stem.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) || numbered("com")
        || numbered("lpt")
}

fn refuse_marked_or_unsafe(entries: &[Entry], prefix: &str) -> Result<(), String> {
    let folder = prefix.strip_suffix('/').unwrap_or_default();
    for entry in entries {
        let name = &entry.name;
        if !prefix.is_empty() && name != folder && !name.starts_with(prefix) {
            continue;
        }
        let relative = name.strip_prefix(prefix).unwrap_or(name);
        let parts = parts(relative);
        let marker =
            |part: &&str| portable(part.split(':').next().unwrap_or_default()) == OFFICIAL_MARKER;
        if parts.iter().any(marker) {
            return Err(format!(
                "theme zip contains reserved official theme ownership marker: {name}"
            ));
        }
        if parts.iter().any(|part| unsafe_character(part)) {
            return Err(format!("unsafe theme zip entry path: {name}"));
        }
        if parts.iter().any(|part| reserved_device(part)) {
            return Err(format!(
                "unsafe Windows device name in theme zip entry: {name}"
            ));
        }
    }
    Ok(())
}

fn safe_target(staging: &Path, relative: &str) -> Result<PathBuf, String> {
    let parts = parts(relative);
    let bad = |part: &&str| {
        **part == *"." || **part == *".." || unsafe_character(part) || reserved_device(part)
    };
    if parts.is_empty() || parts.iter().any(bad) {
        return Err(format!("unsafe theme zip entry path: {relative}"));
    }
    Ok(parts
        .iter()
        .fold(staging.to_path_buf(), |path, part| path.join(part)))
}

fn extract(bytes: &[u8], entry: &Entry) -> Result<Vec<u8>, String> {
    let at = entry.offset as usize;
    if u32_at(bytes, at).ok() != Some(0x0403_4b50) {
        return Err(format!("invalid zip local header for {}", entry.name));
    }
    if entry.size > MAX_ENTRY_BYTES {
        return Err(format!(
            "zip entry exceeds {MAX_ENTRY_BYTES} bytes: {}",
            entry.name
        ));
    }
    let name_length = usize::from(u16_at(bytes, at + 26)?);
    let extra = usize::from(u16_at(bytes, at + 28)?);
    let start = at + 30 + name_length + extra;
    let data = (bytes.get(start..start + entry.compressed as usize))
        .ok_or_else(|| format!("zip entry data is out of bounds: {}", entry.name))?;
    let output = match entry.method {
        0 => data.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_ENTRY_BYTES as usize)
            .map_err(|_| format!("zip entry cannot be inflated: {}", entry.name))?,
        method => {
            return Err(format!(
                "unsupported zip compression method {method} for {}",
                entry.name
            ));
        }
    };
    if output.len() != entry.size as usize {
        return Err(format!("zip entry size mismatch: {}", entry.name));
    }
    Ok(output)
}

/// A folder name from what the package calls itself, as upstream `sanitizeThemeDirName`.
fn sanitize(value: &str) -> String {
    let replaced: String = (value.trim().chars())
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || u32::from(c) < 0x20 {
                '-'
            } else {
                c
            }
        })
        .collect();
    let mut joined = String::new();
    for c in replaced.chars() {
        let c = if c.is_whitespace() { '-' } else { c };
        if !(c == '-' && joined.ends_with('-')) {
            joined.push(c);
        }
    }
    let edge = |c: char| c == '.' || c == '-' || c.is_whitespace();
    let trimmed = joined.trim_matches(edge);
    trimmed.chars().take(80).collect()
}
