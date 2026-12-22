//! The Feishu/Lark long connection, written from the open platform's description of it (the
//! `pbbp2` frame the official SDKs use): a WebSocket whose binary messages are protobuf frames.
//! Control frames carry pings and pongs; data frames carry events, which are acknowledged at once.
//!
//! Not checked against the real service: the owner's check covers it.

use serde_json::{Value, json};

pub const CONTROL: i32 = 0;
pub const DATA: i32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub seq: u64,
    pub log: u64,
    pub service: i32,
    pub method: i32,
    pub headers: Vec<(String, String)>,
    pub encoding: Option<String>,
    pub kind: Option<String>,
    pub payload: Vec<u8>,
    pub log_new: Option<u64>,
}

impl Frame {
    pub fn header(&self, key: &str) -> Option<&str> {
        (self.headers.iter())
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn ping(service: i32) -> Self {
        Self {
            service,
            method: CONTROL,
            headers: vec![("type".into(), "ping".into())],
            ..Self::default()
        }
    }

    /// The acknowledgement of a data frame: the same frame, its handling time, and `200`.
    pub fn ack(&self, millis: u128) -> Self {
        let mut ack = self.clone();
        ack.headers.push(("biz_rt".into(), millis.to_string()));
        ack.payload = json!({"code": 200}).to_string().into_bytes();
        ack
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        varint_field(&mut out, 1, self.seq);
        varint_field(&mut out, 2, self.log);
        varint_field(&mut out, 3, self.service as i64 as u64);
        varint_field(&mut out, 4, self.method as i64 as u64);
        for (key, value) in &self.headers {
            let mut header = Vec::new();
            bytes_field(&mut header, 1, key.as_bytes());
            bytes_field(&mut header, 2, value.as_bytes());
            bytes_field(&mut out, 5, &header);
        }
        if let Some(encoding) = &self.encoding {
            bytes_field(&mut out, 6, encoding.as_bytes());
        }
        if let Some(kind) = &self.kind {
            bytes_field(&mut out, 7, kind.as_bytes());
        }
        if !self.payload.is_empty() {
            bytes_field(&mut out, 8, &self.payload);
        }
        if let Some(log) = self.log_new {
            varint_field(&mut out, 9, log);
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut frame = Self::default();
        let mut reader = Reader { bytes, at: 0 };
        while let Some((field, wire)) = reader.key() {
            match (field, wire) {
                (1, 0) => frame.seq = reader.varint()?,
                (2, 0) => frame.log = reader.varint()?,
                (3, 0) => frame.service = reader.varint()? as i32,
                (4, 0) => frame.method = reader.varint()? as i32,
                (5, 2) => {
                    let mut header = Reader {
                        bytes: reader.bytes()?,
                        at: 0,
                    };
                    let (mut key, mut value) = (String::new(), String::new());
                    while let Some((field, wire)) = header.key() {
                        match (field, wire) {
                            (1, 2) => key = String::from_utf8(header.bytes()?.to_vec()).ok()?,
                            (2, 2) => value = String::from_utf8(header.bytes()?.to_vec()).ok()?,
                            _ => header.skip(wire)?,
                        }
                    }
                    frame.headers.push((key, value));
                }
                (6, 2) => frame.encoding = Some(String::from_utf8(reader.bytes()?.to_vec()).ok()?),
                (7, 2) => frame.kind = Some(String::from_utf8(reader.bytes()?.to_vec()).ok()?),
                (8, 2) => frame.payload = reader.bytes()?.to_vec(),
                (9, 0) => frame.log_new = Some(reader.varint()?),
                (_, wire) => reader.skip(wire)?,
            }
        }
        (reader.at == bytes.len()).then_some(frame)
    }
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn varint_field(out: &mut Vec<u8>, field: u64, value: u64) {
    varint(out, field << 3);
    varint(out, value);
}

fn bytes_field(out: &mut Vec<u8>, field: u64, value: &[u8]) {
    varint(out, (field << 3) | 2);
    varint(out, value.len() as u64);
    out.extend_from_slice(value);
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn varint(&mut self) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *self.bytes.get(self.at)?;
            self.at += 1;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn key(&mut self) -> Option<(u64, u8)> {
        if self.at >= self.bytes.len() {
            return None;
        }
        let key = self.varint()?;
        Some((key >> 3, (key & 7) as u8))
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let len = usize::try_from(self.varint()?).ok()?;
        let end = self.at.checked_add(len)?;
        let out = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(out)
    }

    fn skip(&mut self, wire: u8) -> Option<()> {
        match wire {
            0 => self.varint().map(|_| ()),
            1 => {
                self.at = self.at.checked_add(8).filter(|e| *e <= self.bytes.len())?;
                Some(())
            }
            2 => self.bytes().map(|_| ()),
            5 => {
                self.at = self.at.checked_add(4).filter(|e| *e <= self.bytes.len())?;
                Some(())
            }
            _ => None,
        }
    }
}

/// The `service_id` the connection address names, used on pings.
pub fn service_id(address: &str) -> i32 {
    let query = address.split_once('?').map_or("", |(_, q)| q);
    (query.split('&'))
        .find_map(|pair| pair.strip_prefix("service_id="))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// Joins the parts of a split event; `None` until every part is in.
#[derive(Default)]
pub struct Parts {
    pending: Vec<(String, Vec<Option<Vec<u8>>>)>,
}

impl Parts {
    pub fn add(&mut self, frame: &Frame) -> Option<Vec<u8>> {
        let sum: usize = frame
            .header("sum")
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        if sum <= 1 {
            return Some(frame.payload.clone());
        }
        let id = frame.header("message_id").unwrap_or_default().to_owned();
        let seq: usize = frame
            .header("seq")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if seq >= sum || sum > 64 {
            return None;
        }
        let at = match self.pending.iter().position(|(i, _)| *i == id) {
            Some(at) => at,
            None => {
                // A few events at a time; the oldest unfinished one goes.
                if self.pending.len() >= 16 {
                    self.pending.remove(0);
                }
                self.pending.push((id.clone(), vec![None; sum]));
                self.pending.len() - 1
            }
        };
        let parts = &mut self.pending[at].1;
        if parts.len() != sum {
            return None;
        }
        parts[seq] = Some(frame.payload.clone());
        if parts.iter().all(Option::is_some) {
            let (_, parts) = self.pending.remove(at);
            return Some(parts.into_iter().flatten().flatten().collect());
        }
        None
    }
}

/// A card tap from an event payload: schema 2.0 events carry it under `event`, with the
/// header's fields alongside, as the SDK's dispatcher flattens them.
pub fn card_action(payload: &[u8]) -> Option<Value> {
    let data: Value = serde_json::from_slice(payload).ok()?;
    if data["schema"] == "2.0" {
        if data["header"]["event_type"] != "card.action.trigger" {
            return None;
        }
        let mut out = data["header"].as_object().cloned().unwrap_or_default();
        for (key, value) in data["event"].as_object()? {
            out.insert(key.clone(), value.clone());
        }
        return Some(Value::Object(out));
    }
    // The older callback shape: the action at the top level.
    data.get("action").is_some().then_some(data)
}
