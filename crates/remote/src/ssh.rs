//! The arguments of `ssh`, and what its errors mean, as the original's `remote-ssh-runtime.js`.

use crate::profile::Profile;
use std::time::Duration;

/// Never asks anything, and leaves nothing of this Mac open to the other computer.
const ALWAYS: [&str; 9] = [
    "BatchMode=yes",
    "ConnectTimeout=15",
    "ServerAliveInterval=15",
    "ServerAliveCountMax=3",
    // A shared connection would outlive this one, or carry its forwarding.
    "ControlMaster=no",
    "ControlPath=none",
    "ForwardAgent=no",
    "ForwardX11=no",
    "PermitLocalCommand=no",
];

/// Up to the host. The command to run there goes after them.
pub fn arguments(profile: &Profile, extra: &[String]) -> Vec<String> {
    let mut out = vec!["-T".to_string()];
    for option in ALWAYS {
        out.extend(["-o".to_string(), option.to_string()]);
    }
    if let Some(path) = &profile.key_file {
        out.extend(["-i".to_string(), path.clone()]);
    }
    if let Some(port) = profile.port {
        out.extend(["-p".to_string(), port.to_string()]);
    }
    out.extend_from_slice(extra);
    out.push(profile.host.clone());
    out
}

/// Said once the forwarding is open.
pub const READY: &str = "clawd-native-ready";

/// What the relay's folder there is called in the errors when it is missing.
pub const OLD_HOOKS: &str = "clawd-native: install the hooks again";

/// For the owner's own Terminal: this one may ask for a password, a passphrase or whether the
/// computer is the right one.
pub fn terminal_arguments(profile: &Profile) -> Vec<String> {
    let mut out = vec!["-o".to_string(), "BatchMode=no".into()];
    if let Some(path) = &profile.key_file {
        out.extend(["-i".to_string(), path.clone()]);
    }
    if let Some(port) = profile.port {
        out.extend(["-p".to_string(), port.to_string()]);
    }
    out.push(profile.host.clone());
    out
}

/// `local` is the ingress of this profile. The program there says it is open and then waits
/// for our end to close, so that nothing stays behind when the app dies. Its output stays open:
/// the end of it is how a lost connection is noticed. Hooks of an earlier version have no relay;
/// then the forwarding alone goes on.
pub fn tunnel_arguments(profile: &Profile, local: u16) -> Vec<String> {
    let forward = format!("127.0.0.1:{}:127.0.0.1:{local}", profile.remote_port);
    let mut extra = vec!["-o".to_string(), "ExitOnForwardFailure=yes".into()];
    if !profile.stdio {
        extra.extend(["-R".to_string(), forward]);
    }
    let mut out = arguments(profile, &extra);
    let root = match profile.root() {
        root if root.is_empty() => root,
        root => format!("/{root}"),
    };
    let relay = format!("$HOME{root}/.clawd-native/hooks/clawd-native-relay.sh");
    let (port, otherwise) = if profile.stdio {
        (
            profile.remote_port,
            format!("echo \"{OLD_HOOKS}\" >&2; exit 1"),
        )
    } else {
        (0, format!("echo {READY}; exec cat"))
    };
    // Whatever the shell there is, `sh` reads this.
    out.push(format!(
        "exec sh -c 'if [ -f \"{relay}\" ]; then exec sh \"{relay}\" {port}; fi; {otherwise}'"
    ));
    out
}

/// Why it did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Refused,
    HostKey,
    PortTaken,
    OldHooks,
    Configuration,
    KeyFile,
    UnknownHost,
    Network,
    Other,
}

impl Reason {
    /// Waiting does not fix it.
    pub fn is_final(self) -> bool {
        !matches!(self, Self::Network | Self::Other)
    }
}

pub fn reason(errors: &str) -> Reason {
    let errors = errors.to_ascii_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|part| errors.contains(part));
    if has(&["permission denied"]) {
        Reason::Refused
    } else if has(&["host key verification failed"]) {
        Reason::HostKey
    } else if has(&["remote port forwarding failed"]) {
        Reason::PortTaken
    } else if has(&[OLD_HOOKS]) {
        Reason::OldHooks
    } else if has(&["bad configuration option"]) {
        Reason::Configuration
    } else if has(&["no such identity", "cannot read identity"])
        || (has(&["identity file "]) && has(&[" not accessible"]))
    {
        Reason::KeyFile
    } else if has(&["could not resolve hostname"]) {
        Reason::UnknownHost
    } else if has(&[
        "connection timed out",
        "connection refused",
        "connection reset",
        "network is unreachable",
        "broken pipe",
        "operation timed out",
    ]) {
        Reason::Network
    } else {
        Reason::Other
    }
}

/// How long to wait after so many failures in a row, from 0.
pub fn wait(failures: usize) -> Duration {
    const SECONDS: [u64; 5] = [5, 15, 45, 120, 300];
    Duration::from_secs(SECONDS[failures.min(SECONDS.len() - 1)])
}
