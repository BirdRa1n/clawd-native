//! Programs the user registers by hand, as the original's `src/custom-applications.js`: any tool
//! that posts its state to the app's address can be followed once registered. Its id is made from
//! the program's path, so registering it again finds the same entry.

use crate::system;
use crate::windows_command::is_windows_path;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

pub const MAX: usize = 32;
/// Folder entries looked at.
const MAX_ENTRIES: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    pub id: String,
    pub name: String,
    /// What the user picked: the program, its folder or its `.app`.
    pub source_path: String,
    pub executable_path: String,
    pub process_name: String,
    /// `code` or `work`.
    pub category: String,
}

impl Application {
    pub fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "sourcePath": self.source_path,
            "executablePath": self.executable_path,
            "processName": self.process_name,
            "category": self.category,
        })
    }
}

/// `custom-<slug>-<12 hex>`.
pub fn is_id(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("custom-") else {
        return false;
    };
    let Some((slug, hash)) = rest.rsplit_once('-') else {
        return false;
    };
    !slug.is_empty()
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && hash.len() == 12
        && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn clean(value: Option<&Value>, max: usize) -> String {
    let text = value
        .and_then(Value::as_str)
        .unwrap_or("")
        .replace('\0', "");
    // The original cuts UTF-16 units; characters are close enough and never split one.
    text.trim().chars().take(max).collect()
}

/// The saved entries that are valid, without repeats, at most [`MAX`].
pub fn from_settings(value: &Value) -> Vec<Application> {
    let mut found: Vec<Application> = Vec::new();
    for item in value.as_array().into_iter().flatten() {
        let Some(item) = item.as_object() else {
            continue;
        };
        let get = |key: &str, max| clean(item.get(key), max);
        let application = Application {
            id: get("id", 80),
            name: get("name", 80),
            source_path: get("sourcePath", 2048),
            executable_path: get("executablePath", 2048),
            process_name: get("processName", 260),
            category: if item.get("category") == Some(&"work".into()) {
                "work".into()
            } else {
                "code".into()
            },
        };
        let complete = is_id(&application.id)
            && !application.name.is_empty()
            && !application.source_path.is_empty()
            && !application.executable_path.is_empty()
            && !application.process_name.is_empty();
        if !complete || found.iter().any(|other| other.id == application.id) {
            continue;
        }
        found.push(application);
        if found.len() >= MAX {
            break;
        }
    }
    found
}

/// The ids to follow, for the server.
pub fn ids(settings: &Map<String, Value>) -> Vec<String> {
    let saved = settings.get("customApplications").unwrap_or(&Value::Null);
    from_settings(saved).into_iter().map(|app| app.id).collect()
}

/// The name shown, from the program's file name.
pub fn name_of(path: &str) -> String {
    let (stem, _) = split_extension(base_name(path));
    let mut name = String::new();
    let mut gap = false;
    for c in stem.chars() {
        if c == '-' || c == '_' || c.is_whitespace() {
            gap = true;
        } else {
            if gap && !name.is_empty() {
                name.push(' ');
            }
            gap = false;
            name.push(c);
        }
    }
    if name.is_empty() {
        "Custom application".into()
    } else {
        name
    }
}

pub fn id_of(executable_path: &str, name: &str) -> String {
    let lower = name.to_lowercase();
    let mut slug = String::new();
    let mut gap = false;
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !slug.is_empty() {
                slug.push('-');
            }
            gap = false;
            slug.push(c);
        } else {
            gap = true;
        }
    }
    // As the original: a gap at the start is a `-`, removed; one at the end is dropped.
    let mut slug: String = slug.chars().take(32).collect();
    if slug.is_empty() {
        slug = "app".into();
    }
    // Windows does not tell capitals apart.
    let hash = if is_windows_path(executable_path) {
        sha256(executable_path.to_lowercase().as_bytes())
    } else {
        sha256(executable_path.as_bytes())
    };
    let hex: String = hash[..6].iter().map(|b| format!("{b:02x}")).collect();
    format!("custom-{slug}-{hex}")
}

fn base_name(path: &str) -> &str {
    let ends = |c: char| c == '/' || (cfg!(windows) && c == '\\');
    path.trim_end_matches(ends)
        .rsplit(ends)
        .next()
        .unwrap_or(path)
}

/// As Node's `path.extname`: a name that starts with its only dot has none.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 && !name[..at].bytes().all(|b| b == b'.') => name.split_at(at),
        _ => (name, ""),
    }
}

fn is_launchable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && system::is_launchable(path, &meta))
}

/// The program a folder stands for: one named as the folder, never an updater or uninstaller.
fn find_program(folder: &Path) -> Option<String> {
    let folder_text = folder.to_string_lossy();
    if cfg!(not(windows)) && folder_text.to_lowercase().ends_with(".app") {
        return find_program(&folder.join("Contents/MacOS"));
    }
    let folder_name = base_name(&folder_text).to_lowercase();
    let mut best: Option<(i32, String)> = None;
    for item in fs::read_dir(folder).ok()?.flatten().take(MAX_ENTRIES) {
        let path = item.path();
        if !item.file_type().is_ok_and(|kind| kind.is_file()) || !is_launchable(&path) {
            continue;
        }
        let text = path.to_string_lossy().into_owned();
        let (stem, _) = split_extension(base_name(&text));
        let stem = stem.to_lowercase();
        let mut score = 10;
        if stem == folder_name {
            score += 100;
        } else if stem.contains(&folder_name) || folder_name.contains(&stem) {
            score += 30;
        }
        const HELPERS: [&str; 10] = [
            "unins",
            "uninstall",
            "update",
            "updater",
            "helper",
            "crash",
            "report",
            "service",
            "setup",
            "install",
        ];
        if HELPERS.iter().any(|word| stem.contains(word)) {
            score -= 100;
        }
        let better = match &best {
            None => true,
            Some((top, path)) => score > *top || (score == *top && text < *path),
        };
        if better {
            best = Some((score, text));
        }
    }
    best.filter(|(score, _)| *score >= 0).map(|(_, path)| path)
}

/// What the user picked, as an entry to save; `None` when it is no program.
pub fn identify(source: &str) -> Option<Application> {
    let source: String = source.replace('\0', "").trim().chars().take(2048).collect();
    if source.is_empty() {
        return None;
    }
    let path = Path::new(&source);
    let meta = fs::metadata(path).ok()?;
    let executable_path = if meta.is_dir() {
        find_program(path)?
    } else if is_launchable(path) {
        source.clone()
    } else {
        return None;
    };
    let name = name_of(&executable_path);
    let process_name = base_name(&executable_path).to_owned();
    let process_name = process_name
        .strip_suffix(".app")
        .unwrap_or(&process_name)
        .to_owned();
    Some(Application {
        id: id_of(&executable_path, &name),
        name,
        source_path: source,
        executable_path,
        process_name,
        category: "code".into(),
    })
}

/// SHA-256, for the id's twelve characters and for Doctor's reading of Codex's trust.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (value, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *value = value.wrapping_add(add);
        }
    }
    let mut out = [0u8; 32];
    for (i, value) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&value.to_be_bytes());
    }
    out
}
