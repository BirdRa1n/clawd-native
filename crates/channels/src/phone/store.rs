//! Paired phones, as the original's `mobile-device-store.js` without the old shared token: each
//! device has its own token, kept only as a hash once in use; a pairing code is eight Crockford
//! characters for ten minutes; at most twenty devices. The file is written whole, owner-only,
//! synced, then renamed into place, and a failed write leaves the accepted credentials unchanged.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAX_DEVICES: usize = 20;
const PAIR_TTL_MS: u64 = 10 * 60 * 1000;
const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    getrandom::fill(&mut buffer).expect("the system's random source");
    buffer.iter().map(|b| format!("{b:02x}")).collect()
}

/// An installation id the page makes once: `c_` and 22 URL-safe characters.
pub fn valid_cid(cid: &str) -> bool {
    cid.len() == 24
        && cid.starts_with("c_")
        && cid[2..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// As typed: case and hyphens do not matter.
pub fn normalize_code(code: &str) -> String {
    code.to_ascii_uppercase().replace('-', "")
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Pairing {
    pub code: String,
    pub expires_at: u64,
}

fn new_pairing(now: u64) -> Pairing {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the system's random source");
    Pairing {
        code: bytes
            .iter()
            .map(|b| ALPHABET[usize::from(b & 31)] as char)
            .collect(),
        expires_at: now + PAIR_TTL_MS,
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub cid: String,
    /// `pending` until its first token is used, then `active`.
    pub state: String,
    pub current_hash: Option<String>,
    pub current_gen: u64,
    pub current_issued_at: Option<u64>,
    /// The next token, kept until it is first used.
    pub staged: Option<String>,
    pub staged_gen: Option<u64>,
    /// The pairing code a pending device was claimed with, so a retry gets the same token.
    pub pair_code_hash: Option<String>,
    pub created_at: u64,
    pub last_seen_at: u64,
}

impl Device {
    fn valid(&self) -> bool {
        let id_ok = self.id.len() == 18
            && self.id.starts_with("d_")
            && self.id[2..].bytes().all(|b| b.is_ascii_hexdigit());
        let token_ok =
            |t: &str| (32..=64).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_hexdigit());
        let hash_ok = |h: &str| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit());
        if !id_ok || !valid_cid(&self.cid) || !self.pair_code_hash.as_deref().is_none_or(hash_ok) {
            return false;
        }
        let state_ok = match self.state.as_str() {
            "pending" => {
                self.current_hash.is_none()
                    && self.current_gen == 0
                    && self.current_issued_at.is_none()
                    && self.staged.is_some()
            }
            "active" => {
                self.current_hash.as_deref().is_some_and(hash_ok)
                    && self.current_gen >= 1
                    && self.current_issued_at.is_some()
                    && self.pair_code_hash.is_none()
            }
            _ => false,
        };
        let staged_ok = match &self.staged {
            None => self.staged_gen.is_none(),
            Some(token) => token_ok(token) && self.staged_gen == Some(self.current_gen + 1),
        };
        state_ok && staged_ok
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
struct State {
    version: u32,
    devices: Vec<Device>,
    pairing: Pairing,
}

impl State {
    fn valid(&self) -> bool {
        let mut ids: Vec<&str> = self.devices.iter().map(|d| d.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        self.version == 2
            && self.devices.len() <= MAX_DEVICES
            && ids.len() == self.devices.len()
            && self.devices.iter().all(Device::valid)
            && self.pairing.code.len() == 8
            && self.pairing.code.bytes().all(|b| ALPHABET.contains(&b))
    }
}

/// Why a pairing attempt was turned away; the page is told with these close codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// 4004: a wrong, expired or already claimed code.
    Rejected,
    /// 4005: twenty devices.
    Full,
    /// 4003: the file could not be written.
    RetryLater,
}

/// A device as Settings lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub pending: bool,
    pub created_at: u64,
    pub last_seen_at: u64,
}

pub struct Store {
    path: PathBuf,
    state: State,
    /// Something could not be written and waits for the next write.
    dirty: bool,
    now: Box<dyn Fn() -> u64 + Send>,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Writes `bytes` to `path` whole: owner-only, synced, renamed into place.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;
    let draft = folder.join(format!(
        "{}.{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id(),
        random_hex(8)
    ));
    let result = (|| {
        let mut options = std::fs::File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&draft)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&draft, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    result
}

impl Store {
    /// Reads the file; a damaged one is kept aside under a new name and pairing starts over.
    pub fn open(path: &Path, now: impl Fn() -> u64 + Send + 'static) -> Self {
        let now: Box<dyn Fn() -> u64 + Send> = Box::new(now);
        let read = std::fs::read(path);
        let state = match &read {
            Ok(bytes) => serde_json::from_slice::<State>(bytes)
                .ok()
                .filter(State::valid),
            Err(_) => None,
        };
        let mut dirty = false;
        let mut state = state.unwrap_or_else(|| {
            if read.is_ok() {
                let aside = path.with_extension(format!("json.corrupt-{}", now()));
                let _ = std::fs::rename(path, aside);
            }
            dirty = true;
            State {
                version: 2,
                devices: Vec::new(),
                pairing: new_pairing(now()),
            }
        });
        if state.pairing.expires_at <= now() {
            state.pairing = new_pairing(now());
            dirty = true;
        }
        let mut store = Self {
            path: path.to_owned(),
            state,
            dirty,
            now,
        };
        store.retry();
        store
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn now(&self) -> u64 {
        (self.now)()
    }

    /// Writes what is waiting, if anything.
    pub fn retry(&mut self) {
        if self.dirty && self.write(&self.state.clone()).is_ok() {
            self.dirty = false;
        }
    }

    fn write(&self, state: &State) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(state).map_err(std::io::Error::other)?;
        atomic_write(&self.path, &bytes)
    }

    /// Changes a copy, writes it, and only then keeps it.
    fn commit<T>(&mut self, change: impl FnOnce(&mut State, u64) -> T) -> std::io::Result<T> {
        let mut next = self.state.clone();
        let now = self.now();
        let result = change(&mut next, now);
        self.write(&next)?;
        self.state = next;
        self.dirty = false;
        Ok(result)
    }

    /// The code on display, renewed once it runs out.
    pub fn pairing(&mut self) -> Pairing {
        if self.state.pairing.expires_at <= self.now() {
            let fresh = new_pairing(self.now());
            if self.commit(|s, _| s.pairing = fresh.clone()).is_err() {
                // An expired code admits nobody, so the new one may wait for the write.
                self.state.pairing = fresh;
                self.dirty = true;
            }
        }
        self.state.pairing.clone()
    }

    pub fn refresh_pairing(&mut self) -> std::io::Result<Pairing> {
        self.commit(|s, now| {
            s.pairing = new_pairing(now);
            s.pairing.clone()
        })
    }

    pub fn devices(&self) -> Vec<Listed> {
        (self.state.devices.iter())
            .map(|d| Listed {
                id: d.id.clone(),
                name: d.name.clone(),
                pending: d.state == "pending",
                created_at: d.created_at,
                last_seen_at: d.last_seen_at,
            })
            .collect()
    }

    pub fn device(&self, id: &str) -> Option<&Device> {
        self.state.devices.iter().find(|d| d.id == id)
    }

    /// A pairing attempt: a new pending device with its first token, or the same one again when
    /// the same page retries the code it already claimed.
    pub fn claim(
        &mut self,
        code: &str,
        cid: &str,
        agent: &str,
        pwa: bool,
    ) -> Result<Device, Refused> {
        let code = normalize_code(code);
        let code_hash = hash(&code);
        let bound = self
            .state
            .devices
            .iter()
            .find(|d| d.pair_code_hash.as_deref() == Some(code_hash.as_str()));
        if let Some(device) = bound {
            return if device.cid == cid && device.state == "pending" {
                Ok(device.clone())
            } else {
                Err(Refused::Rejected)
            };
        }
        if code != self.state.pairing.code || self.state.pairing.expires_at <= self.now() {
            return Err(Refused::Rejected);
        }
        if self.state.devices.len() >= MAX_DEVICES {
            return Err(Refused::Full);
        }
        let name = device_name(agent, pwa);
        let cid = cid.to_owned();
        self.commit(move |s, now| {
            let device = Device {
                id: format!("d_{}", random_hex(8)),
                name,
                cid,
                state: "pending".into(),
                current_hash: None,
                current_gen: 0,
                current_issued_at: None,
                staged: Some(random_hex(16)),
                staged_gen: Some(1),
                pair_code_hash: Some(code_hash),
                created_at: now,
                last_seen_at: now,
            };
            s.devices.push(device.clone());
            s.pairing = new_pairing(now);
            device
        })
        .map_err(|_| Refused::RetryLater)
    }

    /// Whose token this is. Its staged token is promoted on first use: `promoted` then says
    /// so, and older sockets of that device must close.
    pub fn authenticate(&mut self, token: &str) -> Result<Option<(Device, bool)>, Refused> {
        if token.is_empty() {
            return Ok(None);
        }
        let token_hash = hash(token);
        let Some(found) = (self.state.devices.iter())
            .find(|d| {
                d.current_hash.as_deref() == Some(token_hash.as_str())
                    || d.staged.as_deref() == Some(token)
            })
            .cloned()
        else {
            return Ok(None);
        };
        if found.staged.as_deref() != Some(token) {
            return Ok(Some((found, false)));
        }
        let id = found.id.clone();
        let promoted = self
            .commit(move |s, now| {
                let device = s.devices.iter_mut().find(|d| d.id == id).expect("found");
                device.current_hash = Some(token_hash);
                device.current_gen = device.staged_gen.unwrap_or(device.current_gen + 1);
                device.current_issued_at = Some(now);
                device.staged = None;
                device.staged_gen = None;
                device.state = "active".into();
                device.pair_code_hash = None;
                device.last_seen_at = now;
                device.clone()
            })
            .map_err(|_| Refused::RetryLater)?;
        Ok(Some((promoted, true)))
    }

    /// The next token for an active device whose token is older than `every`, staged and
    /// written before it is offered: its generation and value.
    pub fn rotation(&mut self, id: &str, every_ms: u64) -> Option<(u64, String)> {
        let device = self.device(id)?.clone();
        let due = device.staged.is_none()
            && device
                .current_issued_at
                .is_some_and(|at| at + every_ms <= self.now());
        if due {
            let id = id.to_owned();
            self.commit(move |s, _| {
                if let Some(d) = s.devices.iter_mut().find(|d| d.id == id) {
                    d.staged = Some(random_hex(16));
                    d.staged_gen = Some(d.current_gen + 1);
                }
            })
            .ok()?;
        }
        let device = self.device(id)?;
        Some((device.staged_gen?, device.staged.clone()?))
    }

    pub fn revoke(&mut self, id: &str) -> std::io::Result<bool> {
        if self.device(id).is_none() {
            return Ok(false);
        }
        self.commit(|s, _| s.devices.retain(|d| d.id != id))?;
        Ok(true)
    }

    /// Forgets every device and shows a new code.
    pub fn reset(&mut self) -> std::io::Result<()> {
        self.commit(|s, now| {
            s.devices.clear();
            s.pairing = new_pairing(now);
        })
    }

    /// Kept in memory only: written with the next change.
    pub fn seen(&mut self, id: &str) {
        let now = self.now();
        if let Some(device) = self.state.devices.iter_mut().find(|d| d.id == id) {
            device.last_seen_at = now;
        }
    }
}

fn device_name(agent: &str, pwa: bool) -> String {
    let browser = if agent.contains("Edg/") {
        "Edge"
    } else if agent.contains("Chrome/") {
        "Chrome"
    } else if agent.contains("Safari/") {
        "Safari"
    } else {
        "Browser"
    };
    let platform = if agent.contains("iPhone") {
        "iPhone"
    } else if agent.contains("iPad") {
        "iPad"
    } else if agent.contains("Android") {
        "Android"
    } else {
        "Mobile"
    };
    format!("{platform} · {browser}{}", if pwa { " · PWA" } else { "" })
}
