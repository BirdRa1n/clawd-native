//! Codex Pets: a `pet.json` and its sprite sheet, made into a theme. Ported from upstream
//! `src/codex-pet-adapter.js` and `src/codex-pet-importer.js`.
//!
//! The original wraps the sheet in SVG files with CSS steps. Here each row of the atlas becomes
//! an animated PNG, which the theme engine already plays: no drawing code comes from the
//! package, only pixels.

use crate::js;
use serde_json::{Value, json};
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Goes up when the same package gives another theme.
pub const ADAPTER_VERSION: u32 = 1;
pub const MARKER: &str = ".clawd-codex-pet.json";
pub const THEME_PREFIX: &str = "codex-pet-";
pub const MAX_ZIP_BYTES: u64 = 25 * 1024 * 1024;
pub const MAX_SHEET_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_PET_JSON_BYTES: u64 = 64 * 1024;
const MAX_NAME: usize = 100;
const MAX_DESCRIPTION: usize = 500;
const INTERNAL_SUFFIXES: [&str; 7] = [
    ".localhost",
    ".local",
    ".lan",
    ".home",
    ".internal",
    ".intranet",
    ".corp",
];

/// A row of the atlas: its frames' durations in milliseconds.
pub struct Row {
    pub key: &'static str,
    pub durations: &'static [u32],
}

pub const ROWS: [Row; 9] = [
    Row {
        key: "idle",
        durations: &[280, 110, 110, 140, 140, 320],
    },
    Row {
        key: "running-right",
        durations: &[120, 120, 120, 120, 120, 120, 120, 220],
    },
    Row {
        key: "running-left",
        durations: &[120, 120, 120, 120, 120, 120, 120, 220],
    },
    Row {
        key: "waving",
        durations: &[140, 140, 140, 280],
    },
    Row {
        key: "jumping",
        durations: &[140, 140, 140, 140, 280],
    },
    Row {
        key: "failed",
        durations: &[140, 140, 140, 140, 140, 140, 140, 240],
    },
    Row {
        key: "waiting",
        durations: &[150, 150, 150, 150, 150, 260],
    },
    Row {
        key: "running",
        durations: &[120, 120, 120, 120, 120, 220],
    },
    Row {
        key: "review",
        durations: &[150, 150, 150, 150, 150, 280],
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Atlas {
    pub version: u8,
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
    pub frame_width: u32,
    pub frame_height: u32,
}

pub fn atlas(version: u8) -> Option<Atlas> {
    let rows = match version {
        1 => 9,
        2 => 11,
        _ => return None,
    };
    Some(Atlas {
        version,
        width: 1536,
        height: rows * 208,
        columns: 8,
        rows,
        frame_width: 192,
        frame_height: 208,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Loop,
    Once,
    Still,
}

/// The pictures a theme is made of: file, atlas row, and how it plays.
pub const PICTURES: [(&str, &str, Mode); 12] = [
    ("codex-pet-idle-loop.png", "idle", Mode::Loop),
    ("codex-pet-idle-static.png", "idle", Mode::Still),
    ("codex-pet-waving-loop.png", "waving", Mode::Loop),
    ("codex-pet-waving-once.png", "waving", Mode::Once),
    ("codex-pet-jumping-loop.png", "jumping", Mode::Loop),
    ("codex-pet-jumping-once.png", "jumping", Mode::Once),
    ("codex-pet-failed-loop.png", "failed", Mode::Loop),
    ("codex-pet-waiting-loop.png", "waiting", Mode::Loop),
    ("codex-pet-running-loop.png", "running", Mode::Loop),
    ("codex-pet-review-loop.png", "review", Mode::Loop),
    // The original draws one picture that turns to the side it is dragged to.
    ("codex-pet-drag-left-loop.png", "running-left", Mode::Loop),
    ("codex-pet-drag-right-loop.png", "running-right", Mode::Loop),
];

// ── Import links ──

/// A checked `https` address to download a pet from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub url: String,
    /// Without brackets for an IPv6 address.
    pub host: String,
}

/// `clawd://import-pet?url=https://…`.
pub fn parse_import_link(raw: &str) -> Result<Remote, String> {
    let (scheme, rest) = split_scheme(raw).ok_or("invalid clawd import URL")?;
    if scheme != "clawd" {
        return Err("unsupported protocol".into());
    }
    let (before_hash, _) = rest.split_once('#').unwrap_or((rest, ""));
    let (body, query) = before_hash.split_once('?').unwrap_or((before_hash, ""));
    let action = match body.strip_prefix("//") {
        Some(authority) => {
            let host = authority.split('/').next().unwrap_or_default();
            if host.is_empty() {
                authority.trim_start_matches('/').to_string()
            } else {
                host.to_lowercase()
            }
        }
        None => body.trim_start_matches('/').to_string(),
    };
    if action != "import-pet" {
        let shown = if action.is_empty() {
            "(missing)"
        } else {
            &action
        };
        return Err(format!("unsupported clawd action: {shown}"));
    }
    let remote = query_param(query, "url").filter(|url| !url.is_empty());
    let remote = remote.ok_or("import-pet URL requires a url parameter")?;
    remote_url(&remote)
}

/// An `https` address without credentials, to a host that is not on the local network.
pub fn remote_url(raw: &str) -> Result<Remote, String> {
    let (scheme, rest) = split_scheme(raw.trim()).ok_or("invalid pet URL")?;
    if scheme != "https" {
        return Err("Codex Pet imports require an https URL".into());
    }
    let rest = rest.strip_prefix("//").ok_or("invalid pet URL")?;
    let rest = rest.split('#').next().unwrap_or_default();
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let host_port = match authority.rsplit_once('@') {
        Some(_) => return Err("Codex Pet import URLs must not contain credentials".into()),
        None => authority,
    };
    let (host, port) = if let Some(inner) = host_port.strip_prefix('[') {
        let (address, after) = inner.split_once(']').ok_or("invalid pet URL")?;
        (
            format!("[{}]", address.to_lowercase()),
            after.strip_prefix(':'),
        )
    } else {
        match host_port.split_once(':') {
            Some((host, port)) => (host.to_lowercase(), Some(port)),
            None => (host_port.to_lowercase(), None),
        }
    };
    if host.is_empty() {
        return Err("invalid pet URL".into());
    }
    if !host.is_ascii() || host.contains(|c: char| c.is_ascii_whitespace() || c.is_control()) {
        return Err("Codex Pet import URL must include a valid hostname".into());
    }
    let port = match port {
        None | Some("") | Some("443") => String::new(),
        Some(port) if port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit()) => {
            match port.parse::<u16>() {
                Ok(number) => format!(":{number}"),
                Err(_) => return Err("invalid pet URL".into()),
            }
        }
        Some(_) => return Err("invalid pet URL".into()),
    };
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let blocked = match bare.parse::<Ipv6Addr>() {
        Ok(address) if host.starts_with('[') => blocked_ipv6(address),
        _ => blocked_host(&host),
    };
    if blocked {
        return Err(format!("blocked Codex Pet import host: {host}"));
    }
    let tail = if tail.is_empty() || tail.starts_with('?') {
        format!("/{tail}")
    } else {
        tail.to_string()
    };
    let tail: String = tail
        .bytes()
        .map(|b| match b {
            0x21..=0x7e => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    Ok(Remote {
        url: format!("https://{host}{port}{tail}"),
        host: bare.to_string(),
    })
}

/// As upstream `isBlockedHostname`: `localhost`, local-network names and private addresses. An
/// IPv6 address without brackets is not a host name, and is refused.
pub fn blocked_host(host: &str) -> bool {
    let host = host.to_lowercase();
    if host.is_empty() || !host.is_ascii() || host == "localhost" {
        return true;
    }
    if INTERNAL_SUFFIXES
        .iter()
        .any(|suffix| host.ends_with(suffix))
    {
        return true;
    }
    if host.contains(':') {
        return true;
    }
    match host.parse::<Ipv4Addr>() {
        Ok(address) => blocked_ipv4(address),
        Err(_) => false,
    }
}

/// For the addresses a host name resolves to, before connecting.
pub fn blocked_ip(address: std::net::IpAddr) -> bool {
    match address {
        std::net::IpAddr::V4(address) => blocked_ipv4(address),
        std::net::IpAddr::V6(address) => blocked_ipv6(address),
    }
}

fn blocked_ipv4(address: Ipv4Addr) -> bool {
    let n = u32::from(address);
    let within = |base: [u8; 4], bits: u32| {
        let mask = if bits == 0 {
            0
        } else {
            u32::MAX << (32 - bits)
        };
        n & mask == u32::from(Ipv4Addr::from(base)) & mask
    };
    within([0, 0, 0, 0], 8)
        || within([10, 0, 0, 0], 8)
        || within([100, 64, 0, 0], 10)
        || within([127, 0, 0, 0], 8)
        || within([169, 254, 0, 0], 16)
        || within([172, 16, 0, 0], 12)
        || within([192, 168, 0, 0], 16)
        || within([224, 0, 0, 0], 4)
        || within([240, 0, 0, 0], 4)
}

fn blocked_ipv6(address: Ipv6Addr) -> bool {
    if let Some(v4) = address.to_ipv4_mapped() {
        return blocked_ipv4(v4);
    }
    let first = address.segments()[0];
    address.is_unspecified()
        || address.is_loopback()
        || first & 0xfe00 == 0xfc00
        || first & 0xffc0 == 0xfe80
        || first & 0xff00 == 0xff00
}

fn split_scheme(raw: &str) -> Option<(String, &str)> {
    let (scheme, rest) = raw.split_once(':')?;
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    valid.then(|| (scheme.to_lowercase(), rest))
}

fn query_param(query: &str, wanted: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        (form_decode(key) == wanted).then(|| form_decode(value))
    })
}

fn form_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match bytes[at] {
            b'+' => out.push(b' '),
            b'%' if at + 2 < bytes.len() => match (hex(bytes[at + 1]), hex(bytes[at + 2])) {
                (Some(high), Some(low)) => {
                    out.push((high * 16 + low) as u8);
                    at += 2;
                }
                _ => out.push(b'%'),
            },
            b => out.push(b),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ── Names ──

/// The theme folder's name after `codex-pet-`: the package folder's name when it is already
/// one, or else made of the pet's ID or name.
pub fn slug(package_dir: &str, id: &str, display_name: &str) -> String {
    let folder = package_dir.rsplit(['/', '\\']).next().unwrap_or_default();
    if is_safe_slug(folder) {
        return folder.to_string();
    }
    for value in [id, display_name] {
        let made = slugify(value);
        if !made.is_empty() {
            return made;
        }
    }
    let digest = sha1(format!("{package_dir}|{id}|{display_name}").as_bytes());
    format!("pet-{}", &js::hex(&digest)[..8])
}

fn is_safe_slug(value: &str) -> bool {
    !value.is_empty()
        && value.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

fn slugify(value: &str) -> String {
    let folded: String = value.chars().map(fold).collect::<String>().to_lowercase();
    let mut out = String::new();
    for c in folded.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// Latin letters without their accents, as NFKD with the marks dropped.
fn fold(c: char) -> char {
    const FROM: &str = "ÀÁÂÃÄÅàáâãäåÇçÈÉÊËèéêëÌÍÎÏìíîïÑñÒÓÔÕÖòóôõöÙÚÛÜùúûüÝýÿĀāĂăĄąĆćĈĉĊċČčĎďĒēĔĕĖėĘęĚěĜĝĞğĠġĢģĤĥĨĩĪīĬĭĮįİĴĵĶķĹĺĻļĽľŃńŅņŇňŌōŎŏŐőŔŕŖŗŘřŚśŜŝŞşŠšŢţŤťŨũŪūŬŭŮůŰűŲųŴŵŶŷŸŹźŻżŽž";
    const TO: &str = "AAAAAAaaaaaaCcEEEEeeeeIIIIiiiiNnOOOOOoooooUUUUuuuuYyyAaAaAaCcCcCcCcDdEeEeEeEeEeGgGgGgGgHhIiIiIiIiIJjKkLlLlLlNnNnNnOoOoOoRrRrRrSsSsSsSsTtTtUuUuUuUuUuUuWwYyYZzZzZz";
    match FROM.chars().position(|from| from == c) {
        Some(at) => TO.chars().nth(at).unwrap_or(c),
        None => c,
    }
}

/// SHA-1, only for the original's fallback folder names.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in message.chunks(64) {
        let mut w = [0u32; 80];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let next = (a.rotate_left(5))
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = next;
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e]) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn clamp(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

// ── Packages ──

/// A package that can be made into a theme.
#[derive(Clone, Debug)]
pub struct Package {
    pub dir: PathBuf,
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub slug: String,
    /// Inside `dir`, with forward slashes.
    pub sheet_path: String,
    pub sheet: PathBuf,
    pub atlas: Atlas,
    pub manifest: Value,
    /// Size and change time of `pet.json` and the sheet, to tell when to make the theme again.
    pub stamp: [u64; 4],
}

struct Sheet {
    width: u32,
    height: u32,
    has_alpha: bool,
    plain_rgba: bool,
}

/// Checks a package folder, with the original's messages.
pub fn validate(dir: &Path) -> Result<Package, Vec<String>> {
    let mut errors = Vec::new();
    let pet_json = dir.join("pet.json");
    let mut manifest = None;
    match fs::metadata(&pet_json) {
        Ok(meta) if meta.is_file() && meta.len() > MAX_PET_JSON_BYTES => {
            errors.push(format!("pet.json exceeds {MAX_PET_JSON_BYTES} bytes"));
        }
        Ok(meta) if meta.is_file() => match fs::read(&pet_json)
            .map(|bytes| serde_json::from_slice::<Value>(&bytes).map_err(|error| error.to_string()))
        {
            Ok(Ok(value)) if value.is_object() => manifest = Some(value),
            Ok(Ok(_)) => errors.push("pet.json must be a JSON object".into()),
            Ok(Err(error)) => errors.push(format!("invalid pet.json: {error}")),
            Err(error) => errors.push(format!("invalid pet.json: {error}")),
        },
        _ => errors.push("missing pet.json".into()),
    }
    let text = |key: &str| {
        let value = manifest.as_ref().and_then(|m| m[key].as_str());
        value.unwrap_or_default().to_string()
    };
    let id = text("id").trim().to_string();
    let display_name = match text("displayName") {
        name if !name.trim().is_empty() => clamp(&name, MAX_NAME),
        _ => clamp(&id, MAX_NAME),
    };
    let description = clamp(&text("description"), MAX_DESCRIPTION);
    let sheet_path = text("spritesheetPath").trim().to_string();
    let version = match manifest.as_ref().map(|m| &m["spriteVersionNumber"]) {
        None | Some(Value::Null) => Some(1),
        Some(value) => value
            .as_u64()
            .filter(|v| *v == 1 || *v == 2)
            .map(|v| v as u8),
    };
    if manifest.is_some() {
        if id.is_empty() {
            errors.push("pet.json id must be a non-empty string".into());
        }
        if sheet_path.is_empty() {
            errors.push("pet.json spritesheetPath must be a non-empty string".into());
        }
        if version.is_none() {
            errors.push("pet.json spriteVersionNumber must be 1 or 2".into());
        }
    }
    let atlas = version.and_then(atlas);
    let mut sheet = None;
    let mut relative = None;
    if !sheet_path.is_empty() {
        match relative_path(&sheet_path) {
            Err(error) => errors.push(error),
            Ok(path) => {
                let extension = path.rsplit_once('.').map(|(_, end)| end.to_lowercase());
                let extension = extension.unwrap_or_default();
                if extension != "webp" && extension != "png" {
                    errors.push("spritesheetPath must point to .webp or .png".into());
                }
                let absolute = dir.join(&path);
                match fs::metadata(&absolute) {
                    Ok(meta) if meta.is_file() => {
                        if meta.len() > MAX_SHEET_BYTES {
                            errors.push(format!("spritesheet exceeds {MAX_SHEET_BYTES} bytes"));
                        } else if extension == "png" || extension == "webp" {
                            match inspect(&absolute, &extension, atlas) {
                                Ok((info, problems)) => {
                                    sheet = Some(info);
                                    errors.extend(problems);
                                }
                                Err(error) => errors.push(error),
                            }
                        }
                    }
                    _ => errors.push(format!("spritesheet not found: {path}")),
                }
                relative = Some(path);
            }
        }
    }
    if let (Some(info), Some(atlas)) = (&sheet, atlas)
        && (info.width != atlas.width || info.height != atlas.height)
    {
        errors.push(format!(
            "spritesheet for spriteVersionNumber {} must be {}x{}, got {}x{}",
            atlas.version, atlas.width, atlas.height, info.width, info.height
        ));
    }
    if sheet.as_ref().is_some_and(|info| !info.has_alpha) {
        errors.push("spritesheet must include an alpha channel".into());
    }
    let (Some(manifest), Some(atlas), Some(sheet_path), true) =
        (manifest, atlas, relative, errors.is_empty())
    else {
        return Err(errors);
    };
    let sheet = dir.join(&sheet_path);
    let dir_text = dir.to_string_lossy();
    Ok(Package {
        slug: slug(&dir_text, &id, &display_name),
        stamp: [
            stamp(&dir.join("pet.json")),
            size(&dir.join("pet.json")),
            stamp(&sheet),
            size(&sheet),
        ],
        dir: dir.to_path_buf(),
        id,
        display_name,
        description,
        sheet_path,
        sheet,
        atlas,
        manifest,
    })
}

fn stamp(path: &Path) -> u64 {
    let modified = fs::metadata(path).and_then(|meta| meta.modified());
    let since = modified
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| since.as_millis() as u64)
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |meta| meta.len())
}

/// Inside the package: not a link, not absolute, no `..`.
pub fn relative_path(value: &str) -> Result<String, String> {
    let has_scheme = split_scheme(value).is_some_and(|(scheme, _)| scheme.len() > 1);
    let drive = value.as_bytes();
    let windows_drive = drive.len() >= 3
        && drive[0].is_ascii_alphabetic()
        && drive[1] == b':'
        && (drive[2] == b'/' || drive[2] == b'\\');
    if has_scheme || value.starts_with('/') || windows_drive || value.starts_with("\\\\") {
        return Err("spritesheetPath must be relative".into());
    }
    let normalized = value.replace('\\', "/");
    if normalized.split('/').any(|part| part == "..") {
        return Err("spritesheetPath must not contain traversal segments".into());
    }
    let parts: Vec<&str> = (normalized.split('/'))
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.is_empty() {
        return Err("spritesheetPath must stay inside the package directory".into());
    }
    Ok(parts.join("/"))
}

fn inspect(
    path: &Path,
    extension: &str,
    atlas: Option<Atlas>,
) -> Result<(Sheet, Vec<String>), String> {
    let bytes =
        fs::read(path).map_err(|error| format!("failed to inspect spritesheet: {error}"))?;
    let info = if extension == "png" {
        png_info(&bytes)?
    } else {
        webp_info(&bytes)?
    };
    let mut errors = Vec::new();
    if extension == "png"
        && info.plain_rgba
        && let Some(atlas) = atlas.filter(|a| a.width == info.width && a.height == info.height)
    {
        let pixels = decode(&bytes)?;
        errors.extend(check_cells(&pixels, atlas));
    }
    Ok((info, errors))
}

fn png_info(bytes: &[u8]) -> Result<Sheet, String> {
    const HEADER: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 33 || bytes[..8] != HEADER || &bytes[12..16] != b"IHDR" {
        return Err(if bytes.len() >= 33 && bytes[..8] == HEADER {
            "spritesheet PNG is missing IHDR".into()
        } else {
            "spritesheet PNG has an invalid header".into()
        });
    }
    let data = &bytes[16..29];
    let word = |at: usize| u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    let (depth, color, interlace) = (data[8], data[9], data[12]);
    Ok(Sheet {
        width: word(0),
        height: word(4),
        has_alpha: color == 4 || color == 6,
        plain_rgba: depth == 8 && color == 6 && interlace == 0,
    })
}

fn webp_info(bytes: &[u8]) -> Result<Sheet, String> {
    if bytes.len() < 16 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err("spritesheet WebP has an invalid RIFF/WEBP header".into());
    }
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let kind = &bytes[at..at + 4];
        let length =
            u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]);
        let start = at + 8;
        let Some(data) = start
            .checked_add(length as usize)
            .and_then(|end| bytes.get(start..end))
        else {
            break;
        };
        let u24 = |at: usize| {
            u32::from(data[at]) | u32::from(data[at + 1]) << 8 | u32::from(data[at + 2]) << 16
        };
        let sheet = |width, height, has_alpha| Sheet {
            width,
            height,
            has_alpha,
            plain_rgba: false,
        };
        match kind {
            b"VP8X" if data.len() >= 10 => {
                return Ok(sheet(1 + u24(4), 1 + u24(7), data[0] & 0x10 != 0));
            }
            b"VP8L" if data.len() >= 5 && data[0] == 0x2f => {
                let bits = u32::from_le_bytes([data[1], data[2], data[3], data[4]]);
                return Ok(sheet(
                    1 + (bits & 0x3fff),
                    1 + ((bits >> 14) & 0x3fff),
                    true,
                ));
            }
            b"VP8 " if data.len() >= 10 => {
                if data[3..6] != [0x9d, 0x01, 0x2a] {
                    return Err("spritesheet WebP VP8 frame header is invalid".into());
                }
                let half =
                    |at: usize| u32::from(u16::from_le_bytes([data[at], data[at + 1]]) & 0x3fff);
                return Ok(sheet(half(6), half(8), false));
            }
            _ => {}
        }
        at = start + length as usize + (length as usize & 1);
    }
    Err("spritesheet WebP is missing its size".into())
}

fn decode(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(64 * 1024 * 1024);
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("failed to inspect spritesheet: {error}"))?;
    reader.limits(limits);
    let picture = reader
        .decode()
        .map_err(|error| format!("failed to inspect spritesheet: {error}"))?;
    Ok(picture.into_rgba8())
}

/// Cells past a row's frames must be empty, and every row must draw something.
fn check_cells(pixels: &image::RgbaImage, atlas: Atlas) -> Vec<String> {
    let used = |row: u32| {
        ROWS.get(row as usize)
            .map_or(atlas.columns, |row| row.durations.len() as u32)
    };
    let mut visible = vec![false; atlas.rows as usize];
    for (x, y, pixel) in pixels.enumerate_pixels() {
        let (row, column) = (y / atlas.frame_height, x / atlas.frame_width);
        if pixel[3] == 0 {
            continue;
        }
        if column < used(row) {
            visible[row as usize] = true;
        } else {
            return vec![format!(
                "unused atlas cell row {row} column {column} must be transparent"
            )];
        }
    }
    match visible.iter().take(ROWS.len()).position(|seen| !seen) {
        Some(row) => vec![format!(
            "atlas row {row} has no visible pixels in active cells"
        )],
        None => Vec::new(),
    }
}

// ── The theme ──

/// The theme's `theme.json`, as the original's with pictures in place of its SVG wrappers.
pub fn theme_json(package: &Package) -> Value {
    let (w, h) = (package.atlas.frame_width, package.atlas.frame_height);
    let version = match &package.manifest["version"] {
        Value::Null | Value::Bool(false) => "1.0.0".to_string(),
        Value::String(text) if text.is_empty() => "1.0.0".to_string(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    let name = if package.display_name.is_empty() {
        &package.id
    } else {
        &package.display_name
    };
    let whole = json!({"x": 0, "y": 0, "w": w, "h": h});
    json!({
        "schemaVersion": 1,
        "name": name,
        "version": version,
        "description": package.description,
        "preview": "codex-pet-idle-loop.png",
        "viewBox": {"x": 0, "y": 0, "width": w, "height": h},
        "layout": {"contentBox": {"x": 0, "y": 0, "width": w, "height": h}},
        "source": {
            "type": "codex-pet",
            "id": package.id,
            "displayName": package.display_name,
            "packagePath": package.dir.to_string_lossy(),
            "spritesheetPath": package.sheet_path,
            "spriteVersionNumber": package.atlas.version,
            "adapterVersion": ADAPTER_VERSION,
        },
        "eyeTracking": {"enabled": false, "states": []},
        "states": {
            "idle": ["codex-pet-idle-loop.png"],
            "thinking": ["codex-pet-review-loop.png"],
            "working": ["codex-pet-running-loop.png"],
            "juggling": ["codex-pet-waving-loop.png"],
            "sweeping": ["codex-pet-running-loop.png"],
            "carrying": ["codex-pet-running-loop.png"],
            "notification": ["codex-pet-waiting-loop.png"],
            "attention": ["codex-pet-jumping-loop.png"],
            "error": ["codex-pet-failed-loop.png"],
            "sleeping": ["codex-pet-idle-static.png"],
        },
        "sleepSequence": {"mode": "direct"},
        "workingTiers": [{"minSessions": 1, "file": "codex-pet-running-loop.png"}],
        "jugglingTiers": [{"minSessions": 1, "file": "codex-pet-waving-loop.png"}],
        "hitBoxes": {"default": whole, "sleeping": whole, "wide": whole},
        "reactions": {
            "drag": {
                "file": "codex-pet-running-loop.png",
                "fileLeft": "codex-pet-drag-left-loop.png",
                "fileRight": "codex-pet-drag-right-loop.png",
            },
            "clickLeft": {"file": "codex-pet-jumping-once.png", "duration": 840},
            "clickRight": {"file": "codex-pet-jumping-once.png", "duration": 840},
            "double": {"files": ["codex-pet-waving-once.png"], "duration": 700},
        },
        "miniMode": {"supported": false},
    })
}

/// One row of the atlas as an animated PNG; a still one is its first frame.
pub fn row_picture(
    sheet: &image::RgbaImage,
    atlas: Atlas,
    row: &str,
    mode: Mode,
) -> Result<Vec<u8>, String> {
    let (index, row) = (ROWS.iter().enumerate())
        .find(|(_, candidate)| candidate.key == row)
        .ok_or_else(|| format!("unknown Codex Pet atlas row: {row}"))?;
    let frames = if mode == Mode::Still {
        1
    } else {
        row.durations.len()
    };
    let (w, h) = (atlas.frame_width, atlas.frame_height);
    let text = |error: png::EncodingError| error.to_string();
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        if mode != Mode::Still {
            let plays = if mode == Mode::Once { 1 } else { 0 };
            encoder.set_animated(frames as u32, plays).map_err(text)?;
        }
        let mut writer = encoder.write_header().map_err(text)?;
        for (column, duration) in row.durations.iter().take(frames).enumerate() {
            let cell = image::imageops::crop_imm(sheet, column as u32 * w, index as u32 * h, w, h);
            let cell = cell.to_image();
            if mode != Mode::Still {
                writer
                    .set_frame_delay(*duration as u16, 1000)
                    .map_err(text)?;
            }
            writer.write_image_data(cell.as_raw()).map_err(text)?;
        }
        writer.finish().map_err(text)?;
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Created,
    Updated,
    Unchanged,
}

fn marker(package: &Package, theme_id: &str) -> Value {
    json!({
        "managedBy": "clawd-native",
        "kind": "codex-pet-theme",
        "schemaVersion": 1,
        "adapterVersion": ADAPTER_VERSION,
        "generatedThemeId": theme_id,
        "sourcePetId": package.id,
        "sourceSpriteVersionNumber": package.atlas.version,
        "sourcePackagePath": package.dir.to_string_lossy(),
        "sourceSpritesheetPath": package.sheet_path,
        "sourceStamp": package.stamp,
    })
}

/// The marker of a theme made here, if it is one.
pub fn read_marker(theme_dir: &Path) -> Option<Value> {
    let value = js::read_json(&theme_dir.join(MARKER))?;
    let ok = value["managedBy"] == "clawd-native"
        && value["kind"] == "codex-pet-theme"
        && value["schemaVersion"] == 1
        && value["generatedThemeId"].is_string()
        && value["sourcePackagePath"].is_string();
    ok.then_some(value)
}

fn same_source(marker: &Value, package: &Package) -> bool {
    marker["sourcePackagePath"].as_str() == Some(&*package.dir.to_string_lossy())
}

/// The theme's folder name: `codex-pet-<slug>`, or with `-2`, `-3`… when a theme that is not
/// this package's has the name.
pub fn theme_id(package: &Package, themes: &Path) -> Result<String, String> {
    let base = format!("{THEME_PREFIX}{}", package.slug);
    for n in 1..1000 {
        let id = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        let dir = themes.join(&id);
        if !dir.exists() || read_marker(&dir).is_some_and(|marker| same_source(&marker, package)) {
            return Ok(id);
        }
    }
    Err(format!(
        "could not allocate a theme for {}",
        package.dir.display()
    ))
}

/// Makes or remakes the package's theme in `themes/`. Everything is made in a hidden folder
/// first, so a failure leaves the theme as it was.
pub fn materialize(package: &Package, themes: &Path) -> Result<(String, Made), String> {
    let id = theme_id(package, themes)?;
    let dir = themes.join(&id);
    let existing = read_marker(&dir);
    let wanted = marker(package, &id);
    if existing.as_ref() == Some(&wanted) && dir.join("theme.json").is_file() {
        return Ok((id, Made::Unchanged));
    }
    let made = if existing.is_some() {
        Made::Updated
    } else {
        Made::Created
    };
    let bytes = fs::read(&package.sheet).map_err(|error| error.to_string())?;
    let sheet = decode(&bytes)?;
    let staging = themes.join(format!(".{id}.{}", js::random_hex(6)));
    let built = (|| -> Result<(), String> {
        let assets = staging.join("assets");
        fs::create_dir_all(&assets).map_err(|error| error.to_string())?;
        for (file, row, mode) in PICTURES {
            let picture = row_picture(&sheet, package.atlas, row, mode)?;
            fs::write(assets.join(file), picture).map_err(|error| error.to_string())?;
        }
        let pretty = |value: &Value| {
            format!(
                "{}\n",
                serde_json::to_string_pretty(value).unwrap_or_default()
            )
        };
        fs::write(staging.join("theme.json"), pretty(&theme_json(package)))
            .map_err(|error| error.to_string())?;
        fs::write(staging.join(MARKER), pretty(&wanted)).map_err(|error| error.to_string())?;
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|error| error.to_string())?;
        }
        fs::rename(&staging, &dir).map_err(|error| error.to_string())
    })();
    if let Err(error) = built {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    Ok((id, made))
}

/// What a sync did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub created: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub invalid: usize,
    pub removed: usize,
    /// Package folder and theme ID.
    pub themes: Vec<(PathBuf, String)>,
    /// The themes whose package is gone but which are in use, and are kept.
    pub kept_orphans: Vec<String>,
    /// Package or theme folder, and what went wrong.
    pub problems: Vec<(PathBuf, Vec<String>)>,
}

/// Makes a theme of each package in `pets` (`~/.codex/pets`), and removes the themes made here
/// whose package is gone, except the one in use.
pub fn sync(pets: &Path, themes: &Path, active: Option<&str>) -> Summary {
    let mut summary = Summary::default();
    let mut folders: Vec<PathBuf> = fs::read_dir(pets)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    if !folders.is_empty() {
        let _ = fs::create_dir_all(themes);
    }
    for folder in folders {
        let package = match validate(&folder) {
            Ok(package) => package,
            Err(errors) => {
                summary.invalid += 1;
                summary.problems.push((folder, errors));
                continue;
            }
        };
        match materialize(&package, themes) {
            Ok((id, made)) => {
                match made {
                    Made::Created => summary.created += 1,
                    Made::Updated => summary.updated += 1,
                    Made::Unchanged => summary.unchanged += 1,
                }
                summary.themes.push((folder, id));
            }
            Err(error) => summary.problems.push((folder, vec![error])),
        }
    }
    for entry in fs::read_dir(themes).into_iter().flatten().flatten() {
        let dir = entry.path();
        let Some(marker) = read_marker(&dir) else {
            continue;
        };
        let source = marker["sourcePackagePath"].as_str().unwrap_or_default();
        if Path::new(source).is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if active == Some(name.as_str()) {
            summary.kept_orphans.push(name);
            continue;
        }
        match fs::remove_dir_all(&dir) {
            Ok(()) => summary.removed += 1,
            Err(error) => summary.problems.push((dir, vec![error.to_string()])),
        }
    }
    summary
}

// ── Zips ──

/// A pet's package, read and not yet installed.
#[derive(Clone, Debug)]
pub struct Parcel {
    manifest: Value,
    sheet_path: String,
    sheet: Vec<u8>,
}

impl Parcel {
    /// Only `pet.json` and its sprite sheet are taken from the zip.
    pub fn from_zip(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_ZIP_BYTES {
            return Err(format!("zip package exceeds {MAX_ZIP_BYTES} bytes"));
        }
        let files = theme::zip_files(bytes)?;
        let pets_json: Vec<&theme::ZipFile> = (files.iter())
            .filter(|file| !file.directory && file.name.rsplit('/').next() == Some("pet.json"))
            .filter(|file| file.name.split('/').count() <= 2)
            .collect();
        let [pet] = pets_json.as_slice() else {
            return Err(
                "zip package must contain exactly one pet.json at the root or inside one top-level folder"
                    .into(),
            );
        };
        let prefix = pet.name.strip_suffix("pet.json").unwrap_or_default();
        let manifest = theme::zip_read(bytes, &pet.name, MAX_PET_JSON_BYTES as u32)?;
        Self::from_manifest(&manifest, |path| {
            theme::zip_read(bytes, &format!("{prefix}{path}"), MAX_SHEET_BYTES as u32)
                .map_err(|_| format!("zip package is missing spritesheet: {path}"))
        })
    }

    /// `sheet` gets the sprite sheet at a path beside `pet.json`.
    pub fn from_manifest(
        manifest: &[u8],
        sheet: impl FnOnce(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        if manifest.len() as u64 > MAX_PET_JSON_BYTES {
            return Err(format!("pet.json exceeds {MAX_PET_JSON_BYTES} bytes"));
        }
        let mut manifest: Value = serde_json::from_slice(manifest)
            .map_err(|error| format!("invalid pet.json: {error}"))?;
        if !manifest.is_object() {
            return Err("invalid pet.json: not an object".into());
        }
        let sheet_path = relative_path(
            (manifest["spritesheetPath"].as_str())
                .unwrap_or_default()
                .trim(),
        )?;
        manifest["spritesheetPath"] = Value::String(sheet_path.clone());
        let sheet = sheet(&sheet_path)?;
        if sheet.len() as u64 > MAX_SHEET_BYTES {
            return Err(format!("spritesheet exceeds {MAX_SHEET_BYTES} bytes"));
        }
        Ok(Self {
            manifest,
            sheet_path,
            sheet,
        })
    }

    pub fn name(&self) -> &str {
        ["displayName", "id"]
            .iter()
            .filter_map(|key| self.manifest[key].as_str())
            .find(|name| !name.trim().is_empty())
            .unwrap_or("Codex Pet")
    }

    fn folder(&self) -> String {
        match slugify(self.manifest["id"].as_str().unwrap_or_default()) {
            made if !made.is_empty() => made,
            _ => slug("", "", self.name()),
        }
    }

    /// Whether a package of the same name is in `pets`.
    pub fn is_installed(&self, pets: &Path) -> bool {
        pets.join(self.folder()).exists()
    }

    /// Puts it in `pets/<folder>/`, checked in a hidden folder before it lands there. One of the
    /// same name is replaced only with `replace`.
    pub fn install(&self, pets: &Path, replace: bool) -> Result<PathBuf, String> {
        let folder = self.folder();
        fs::create_dir_all(pets).map_err(|error| error.to_string())?;
        let target = pets.join(&folder);
        if target.exists() && !replace {
            return Err(format!("a pet named {folder} is already installed"));
        }
        let staging = pets.join(format!(".{folder}.{}", js::random_hex(6)));
        let result = (|| -> Result<(), String> {
            let sheet_file = staging.join(&self.sheet_path);
            fs::create_dir_all(sheet_file.parent().unwrap_or(&staging))
                .map_err(|e| e.to_string())?;
            fs::write(&sheet_file, &self.sheet).map_err(|e| e.to_string())?;
            let text = serde_json::to_string_pretty(&self.manifest).unwrap_or_default();
            fs::write(staging.join("pet.json"), text).map_err(|e| e.to_string())?;
            validate(&staging).map_err(|errors| errors.join("\n"))?;
            if target.exists() {
                fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
            }
            fs::rename(&staging, &target).map_err(|e| e.to_string())
        })();
        if let Err(error) = result {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
        Ok(target)
    }
}

/// The address of the sprite sheet at `path`, beside the `pet.json` at `pet`: the same server
/// and folder, as `path` was already checked.
pub fn sheet_url(pet: &Remote, path: &str) -> Result<Remote, String> {
    if path.to_lowercase().contains("%2e") {
        return Err("pet.json spritesheet must stay in the manifest directory".into());
    }
    let base = pet.url.split('?').next().unwrap_or_default();
    let folder = &base[..=base.rfind('/').ok_or("invalid pet URL")?];
    let path = path.replace('?', "%3F").replace('#', "%23");
    remote_url(&format!("{folder}{path}"))
}

/// The package of the pet that `marker`'s theme was made of, when it is a folder right inside
/// `pets`.
pub fn package_of(marker: &Value, pets: &Path) -> Option<PathBuf> {
    let package = PathBuf::from(marker["sourcePackagePath"].as_str()?);
    let inside = package.parent() == Some(pets)
        && matches!(
            package.components().next_back(),
            Some(std::path::Component::Normal(_))
        );
    (inside && package.is_dir()).then_some(package)
}
