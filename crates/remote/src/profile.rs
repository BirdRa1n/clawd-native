//! A computer the owner added, with the rules of the original's `remote-ssh-profile.js`.

use serde_json::{Map, Value, json};

/// Where the tunnel ends there. The same as the app's own ports, so that a hook's address looks
/// the same on both sides.
pub const PORTS: std::ops::RangeInclusive<u16> = 23433..=23437;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub label: String,
    /// `name` or `user@name`.
    pub host: String,
    /// `None` is what the owner's SSH configuration says.
    pub port: Option<u16>,
    pub key_file: Option<String>,
    pub remote_port: u16,
    pub connect_at_start: bool,
    /// Our own program there carries the connections, where the server forbids SSH's forwarding.
    pub stdio: bool,
    /// The tools there get settings of their own, for an account that several people share.
    pub isolated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    Id,
    Label,
    Host,
    Port,
    KeyFile,
    RemotePort,
    Mode,
}

fn is_id(text: &str) -> bool {
    let fine = |byte: u8| byte.is_ascii_alphanumeric() || b"_-".contains(&byte);
    // The original's word for this computer.
    text != "local" && (1..=64).contains(&text.len()) && text.bytes().all(fine)
}

fn is_name(text: &str) -> bool {
    let fine = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
    // Not `-` first: `ssh` would read it as an option.
    text.bytes()
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && text.bytes().all(fine)
}

pub fn is_host(text: &str) -> bool {
    text.len() <= 255
        && match text.split_once('@') {
            Some((user, name)) => is_name(user) && is_name(name),
            None => is_name(text),
        }
}

fn has_control(text: &str) -> bool {
    text.bytes().any(|byte| byte < 0x20 || byte == 0x7f)
}

impl Profile {
    pub fn parse(value: &Value) -> Result<Self, Wrong> {
        let text = |key: &str| value[key].as_str().unwrap_or_default();
        let (id, label, host) = (text("id"), text("label"), text("host"));
        if !is_id(id) {
            return Err(Wrong::Id);
        }
        if label.is_empty() || label.encode_utf16().count() > 100 || has_control(label) {
            return Err(Wrong::Label);
        }
        if !is_host(host) {
            return Err(Wrong::Host);
        }
        let port = match &value["port"] {
            Value::Null => None,
            port => Some(
                (port.as_u64().and_then(|port| u16::try_from(port).ok()))
                    .filter(|port| *port > 0)
                    .ok_or(Wrong::Port)?,
            ),
        };
        let key_file = match &value["identityFile"] {
            Value::Null => None,
            Value::String(path) if path.is_empty() => None,
            Value::String(path)
                if (path.starts_with('/') || std::path::Path::new(path).is_absolute())
                    && !has_control(path) =>
            {
                Some(path.clone())
            }
            _ => return Err(Wrong::KeyFile),
        };
        let remote_port = match &value["remoteForwardPort"] {
            Value::Null => *PORTS.start(),
            port => (port.as_u64().and_then(|port| u16::try_from(port).ok()))
                .filter(|port| PORTS.contains(port))
                .ok_or(Wrong::RemotePort)?,
        };
        let mode = |key: &str, plain: &str, other: &str| match &value[key] {
            Value::Null => Ok(false),
            Value::String(mode) if mode == plain => Ok(false),
            Value::String(mode) if mode == other => Ok(true),
            _ => Err(Wrong::Mode),
        };
        Ok(Self {
            stdio: mode("tunnelMode", "reverse", "stdio")?,
            isolated: mode("runtimeMode", "account-default", "profile-isolated")?,
            id: id.into(),
            label: label.into(),
            host: host.into(),
            port,
            key_file,
            remote_port,
            connect_at_start: value["connectOnLaunch"] == true,
        })
    }

    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert("id".into(), json!(self.id));
        out.insert("label".into(), json!(self.label));
        out.insert("host".into(), json!(self.host));
        if let Some(port) = self.port {
            out.insert("port".into(), json!(port));
        }
        if let Some(path) = &self.key_file {
            out.insert("identityFile".into(), json!(path));
        }
        out.insert("remoteForwardPort".into(), json!(self.remote_port));
        out.insert("connectOnLaunch".into(), json!(self.connect_at_start));
        if self.stdio {
            out.insert("tunnelMode".into(), "stdio".into());
        }
        if self.isolated {
            out.insert("runtimeMode".into(), "profile-isolated".into());
        }
        Value::Object(out)
    }

    /// The folder there, in the home folder, that holds the tools' settings and ours. Empty is
    /// the home folder itself.
    pub fn root(&self) -> String {
        if self.isolated {
            format!(".clawd-native/profiles/{}", self.id)
        } else {
            String::new()
        }
    }
}

/// The profiles of the setting `remoteSsh`. What breaks a rule is left out, as is the second
/// one with an id.
pub fn list(setting: &Value) -> Vec<Profile> {
    let mut found: Vec<Profile> = Vec::new();
    for value in setting["profiles"].as_array().into_iter().flatten() {
        if let Ok(profile) = Profile::parse(value)
            && found.iter().all(|other| other.id != profile.id)
        {
            found.push(profile);
        }
    }
    found
}
