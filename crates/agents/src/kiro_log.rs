// Adapted from agents/kiro-desktop-log-monitor.js and src/kiro-desktop-interactions.js of
// clawd-on-desk, Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! What Kiro IDE waits for. Its hooks do not say when it asks the user something, but its
//! conversation files do: `~/.kiro/sessions/<bucket>/<session>/messages.jsonl`. Only read.

use crate::system::{Identity, identity};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const POLL: Duration = Duration::from_secs(1);
/// Looking for new conversations costs more than reading the known ones.
const LOOK_EVERY: Duration = Duration::from_secs(5);
const MAX_READ: u64 = 1024 * 1024;
const MAX_LINE: usize = 256 * 1024;
const MAX_FILES: usize = 64;
const MAX_QUESTION: usize = 200;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// A line this much older than the reader is history.
const GRACE_MS: f64 = 5_000.0;

/// One thing Kiro asks: the run, the tool call and how many times it asked.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub run: String,
    pub call: String,
    pub round: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub key: Key,
    pub question: String,
    /// Kiro waits for an answer, not only for a yes or no.
    pub wants_text: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Record {
    Asked(Asked),
    Answered(Key),
    /// The run ended, and all it asked with it.
    Ended {
        run: String,
    },
    /// What the conversation waits for is no longer known.
    Lost,
}

fn clean(text: &str) -> String {
    let clean = text.chars().filter(|c| !c.is_control());
    clean.take(MAX_QUESTION).collect()
}

/// `None` for every other line, and for history.
pub fn parse(line: &str, since_ms: f64) -> Option<Record> {
    let record: Value = serde_json::from_str(line).ok()?;
    let at = match &record["timestamp"] {
        Value::Number(at) => at.as_f64(),
        Value::String(at) => crate::codex_log::parse_time(at).map(|ms| ms as f64),
        _ => None,
    };
    at.filter(|at| *at >= since_ms)?;
    let payload = &record["payload"];
    let text = |name: &str| payload[name].as_str().filter(|text| !text.is_empty());
    let run = text("executionId")?.to_owned();
    let kind = text("type")?;
    if kind == "turn_end" {
        let whole = payload["stopReason"].is_string() && payload["boundarySource"].is_string();
        return whole.then_some(Record::Ended { run });
    }
    let key = Key {
        run,
        call: text("toolCallId")?.into(),
        round: payload["consentRound"].as_u64()?,
    };
    match kind {
        "interaction_resolved" => Some(Record::Answered(key)),
        "pending_interaction" => Some(Record::Asked(Asked {
            key,
            question: clean(payload["question"].as_str()?),
            wants_text: match payload["interactionType"].as_str()? {
                "tool_approval" => false,
                "user_input" => true,
                _ => return None,
            },
        })),
        _ => None,
    }
}

struct Followed {
    session: String,
    /// Another file may take its place.
    /// `None` until it could be opened.
    identity: Option<Identity>,
    offset: u64,
    /// Inside a line too long to keep.
    skipping: bool,
}

pub struct Reader {
    folder: PathBuf,
    since_ms: f64,
    files: BTreeMap<PathBuf, Followed>,
    looked_at: Option<SystemTime>,
}

impl Reader {
    /// `folder` is `~/.kiro/sessions`. What was written before `now` is not reported.
    pub fn new(folder: PathBuf, now: SystemTime) -> Self {
        let ms = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        Self {
            folder,
            since_ms: ms.as_secs_f64() * 1000.0 - GRACE_MS,
            files: BTreeMap::new(),
            looked_at: None,
        }
    }

    /// What is new, with the conversation it is of.
    pub fn poll(&mut self, now: SystemTime) -> Vec<(String, Record)> {
        let mut found = Vec::new();
        let waited = |at: SystemTime| now.duration_since(at).unwrap_or(LOOK_EVERY);
        if self.looked_at.is_none_or(|at| waited(at) >= LOOK_EVERY) {
            self.look(now, &mut found);
            self.looked_at = Some(now);
        }
        for (path, file) in &mut self.files {
            // It may be gone; the next look forgets it.
            let _ = read(path, file, self.since_ms, &mut found);
        }
        found
    }

    fn look(&mut self, now: SystemTime, found: &mut Vec<(String, Record)>) {
        let folders = |folder: &Path| {
            let items = fs::read_dir(folder).into_iter().flatten().flatten();
            items.filter(|item| item.file_type().is_ok_and(|kind| kind.is_dir()))
        };
        let mut recent = Vec::new();
        for bucket in folders(&self.folder) {
            for session in folders(&bucket.path()) {
                let path = session.path().join("messages.jsonl");
                let Ok(info) = fs::metadata(&path) else {
                    continue;
                };
                let changed = info.modified().unwrap_or(UNIX_EPOCH);
                if info.is_file() && now.duration_since(changed).unwrap_or_default() <= DAY {
                    let name = session.file_name().to_string_lossy().into_owned();
                    recent.push((changed, path, name, info));
                }
            }
        }
        recent.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        recent.truncate(MAX_FILES);
        let kept: HashSet<&PathBuf> = recent.iter().map(|(_, path, ..)| path).collect();
        self.files.retain(|path, file| {
            let stays = kept.contains(path);
            if !stays {
                found.push((file.session.clone(), Record::Lost));
            }
            stays
        });
        let is_first = self.looked_at.is_none();
        for (_, path, session, info) in recent {
            self.files.entry(path).or_insert_with_key(|path| {
                let mut file = Followed {
                    session,
                    identity: File::open(path)
                        .and_then(|open| identity(&open, &info))
                        .ok(),
                    offset: 0,
                    skipping: false,
                };
                // Of a conversation that was there already, only what comes next. A new one is
                // read whole: its lines may be younger than the reader.
                if is_first {
                    let _ = File::open(path).and_then(|mut open| to_the_end(&mut open, &mut file));
                }
                file
            });
        }
    }
}

/// After the last whole line: the end of the file may still be being written.
fn to_the_end(open: &mut File, file: &mut Followed) -> io::Result<()> {
    let info = open.metadata()?;
    let length = info.len().min(MAX_LINE as u64 + 1);
    open.seek(SeekFrom::Start(info.len() - length))?;
    let mut tail = Vec::new();
    open.take(length).read_to_end(&mut tail)?;
    let newline = tail.iter().rposition(|byte| *byte == b'\n');
    file.skipping = newline.is_none() && info.len() > MAX_LINE as u64;
    file.offset = match newline {
        Some(at) => info.len() - length + at as u64 + 1,
        None if file.skipping => info.len(),
        None => info.len() - length,
    };
    file.identity = Some(identity(open, &info)?);
    Ok(())
}

fn read(
    path: &Path,
    file: &mut Followed,
    since_ms: f64,
    found: &mut Vec<(String, Record)>,
) -> io::Result<()> {
    let mut open = File::open(path)?;
    let info = open.metadata()?;
    // Written over in place: what was before is no longer the end of a line.
    let mut moved = file.identity != Some(identity(&open, &info)?) || info.len() < file.offset;
    if !moved && file.offset > 0 && !file.skipping {
        let mut before = [0];
        open.seek(SeekFrom::Start(file.offset - 1))?;
        open.read_exact(&mut before)?;
        moved = before != *b"\n";
    }
    if moved {
        to_the_end(&mut open, file)?;
        found.push((file.session.clone(), Record::Lost));
        return Ok(());
    }
    if info.len() == file.offset {
        return Ok(());
    }
    open.seek(SeekFrom::Start(file.offset))?;
    let mut bytes = Vec::new();
    open.take(MAX_READ).read_to_end(&mut bytes)?;
    let mut start = 0;
    for (at, _) in bytes.iter().enumerate().filter(|(_, byte)| **byte == b'\n') {
        let line = &bytes[start..at];
        if !file.skipping && line.len() <= MAX_LINE {
            let record = std::str::from_utf8(line).ok();
            let record = record.and_then(|line| parse(line, since_ms));
            found.extend(record.map(|record| (file.session.clone(), record)));
        }
        file.skipping = false;
        start = at + 1;
    }
    file.offset += start as u64;
    if file.skipping || bytes.len() - start > MAX_LINE {
        file.skipping = true;
        file.offset += (bytes.len() - start) as u64;
    }
    Ok(())
}

/// What each conversation waits for, oldest first.
#[derive(Debug, Default)]
pub struct Pending(BTreeMap<String, VecDeque<(Asked, SystemTime)>>);

impl Pending {
    const MAX_SESSIONS: usize = 200;
    const MAX_ASKED: usize = 20;

    /// Returns whether what the conversation waits for changed.
    pub fn apply(&mut self, session: &str, record: Record, now: SystemTime) -> bool {
        let is_new = !self.0.contains_key(session);
        if let Record::Asked(asked) = record {
            if is_new && self.0.len() >= Self::MAX_SESSIONS {
                self.0.pop_first();
            }
            let waits = self.0.entry(session.into()).or_default();
            if waits.iter().any(|(other, _)| other.key == asked.key) {
                return false;
            }
            waits.push_back((asked, now));
            if waits.len() > Self::MAX_ASKED {
                waits.pop_front();
            }
            return true;
        }
        let Some(waits) = self.0.get_mut(session) else {
            return false;
        };
        let before = waits.len();
        waits.retain(|(asked, _)| match &record {
            Record::Answered(key) => asked.key != *key,
            Record::Ended { run } => asked.key.run != *run,
            Record::Lost => false,
            Record::Asked(_) => true,
        });
        let changed = before != waits.len();
        if waits.is_empty() {
            self.0.remove(session);
        }
        changed
    }

    /// The newest thing it waits for, unless that is a day old: its answer was missed.
    pub fn latest(&self, session: &str, now: SystemTime) -> Option<&Asked> {
        let waits = self.0.get(session)?.iter();
        let young = |at: &SystemTime| now.duration_since(*at).unwrap_or_default() <= DAY;
        let newest = waits.rev().find(|(_, at)| young(at));
        newest.map(|(asked, _)| asked)
    }

    pub fn sessions(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
}
