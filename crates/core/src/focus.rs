//! Bringing a session's terminal to the front on macOS, as `src/focus.js` of the original does:
//! open the app bundle the terminal runs from (or ask System Events when there is none), then
//! pick the iTerm2 tab and the tmux pane. The commands are given to a runner, so nothing here
//! starts a process.

mod panes;

pub use panes::{
    CmuxPanel, Pane, SupersetHome, cmux_panel, cmux_tab, editor_tab, ghostty_tab, herdr_pane,
    orca_pane, superset_workspace,
};

/// Two requests closer than this are one, as in the original.
pub const THROTTLE_MS: u64 = 1500;
/// Tabs and panes are picked a little after the raise, so that it lands first.
pub const TAB_DELAY_MS: u64 = 400;
const SCRIPT_MS: u64 = 1500;
/// The fallback can wait on the Automation consent dialog, which must not be cut short.
const CONSENT_MS: u64 = 15_000;
const OPEN_MS: u64 = 3000;
const PS_MS: u64 = 1000;
const QUICK_MS: u64 = 500;
/// How many processes of the chain the original looks at.
const LOOK_AT: usize = 8;

/// Where a session runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The terminal or the outermost app around the agent.
    pub source: u32,
    chain: Vec<u32>,
    pub tmux_socket: Option<String>,
    pub tmux_client: Option<String>,
    /// The session's folder.
    pub cwd: Option<String>,
    pub pane: Option<Pane>,
}

impl Target {
    /// `chain` goes from the agent up; zeros and repeats are dropped.
    pub fn new(
        source: u32,
        chain: Vec<u32>,
        tmux_socket: Option<String>,
        tmux_client: Option<String>,
    ) -> Self {
        let mut clean: Vec<u32> = Vec::with_capacity(chain.len());
        for pid in chain {
            if pid > 0 && !clean.contains(&pid) {
                clean.push(pid);
            }
        }
        Self {
            source,
            chain: clean,
            tmux_socket,
            tmux_client,
            cwd: None,
            pane: None,
        }
    }

    pub fn chain(&self) -> &[u32] {
        &self.chain
    }
}

/// A program to run, after `delay_ms`, killed after `timeout_ms`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub timeout_ms: u64,
    pub delay_ms: u64,
    /// Added to the environment.
    pub env: Vec<(String, String)>,
    /// What starts so in the environment is left out first.
    pub without: Option<&'static str>,
}

impl Command {
    fn new(program: &str, args: &[&str], timeout_ms: u64) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            timeout_ms,
            delay_ms: 0,
            env: Vec::new(),
            without: None,
        }
    }
}

/// What a program printed. `ok` is false when it failed, timed out or could not start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub ok: bool,
    pub stdout: String,
}

pub type Run<'a> = &'a mut dyn FnMut(&Command) -> Output;

/// How the app was brought forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raised {
    /// `open` with the app bundle, which also brings back minimised windows.
    Opened,
    /// System Events made the process frontmost.
    Frontmost,
    /// None of the processes has a window.
    NoWindow,
    /// The script failed, perhaps because Automation was not allowed.
    Failed,
}

/// Brings the terminal's app forward.
pub fn raise(target: &Target, run: Run) -> Raised {
    let mut candidates = vec![target.source];
    for &pid in &target.chain {
        if candidates.len() >= 3 {
            break;
        }
        if !candidates.contains(&pid) {
            candidates.push(pid);
        }
    }
    let list = join(&candidates, ",");
    // `ps` fails when one of them is gone, but still prints the others.
    let comms = run(&Command::new(
        "ps",
        &["-o", "pid=,comm=", "-p", &list],
        PS_MS,
    ))
    .stdout;
    let comms = parse_comms(&comms);
    let bundle = candidates.iter().find_map(|pid| {
        let comm = comms.iter().find(|(found, _)| found == pid)?;
        bundle_of(comm.1)
    });
    if let Some(bundle) = bundle
        && run(&Command::new("/usr/bin/open", &[bundle], OPEN_MS)).ok
    {
        return Raised::Opened;
    }
    let script = system_events_script(&candidates);
    let out = run(&Command::new("osascript", &["-e", &script], CONSENT_MS));
    match (out.ok, out.stdout.trim()) {
        (false, _) => Raised::Failed,
        (true, "no-gui-process") => Raised::NoWindow,
        (true, _) => Raised::Frontmost,
    }
}

/// Picks the iTerm2 tab whose shell runs the agent.
pub fn iterm_tab(target: &Target, run: Run) {
    if target.chain.is_empty() {
        return;
    }
    let source = target.source.to_string();
    let comm = run(&Command::new(
        "ps",
        &["-o", "comm=", "-p", &source],
        QUICK_MS,
    ));
    if !comm.ok || base_name(comm.stdout.trim()).to_lowercase() != "iterm2" {
        return;
    }
    let shells: Vec<u32> = target
        .chain
        .iter()
        .copied()
        .filter(|pid| *pid != target.source)
        .take(LOOK_AT)
        .collect();
    if shells.is_empty() {
        return;
    }
    let list = join(&shells, ",");
    let ttys = run(&Command::new(
        "ps",
        &["-o", "pid=,tty=", "-p", &list],
        QUICK_MS,
    ));
    if !ttys.ok {
        return;
    }
    // Different on purpose: the original puts whatever it read into the script.
    let Some(tty) = first_tty(&ttys.stdout).filter(|tty| is_device_name(tty)) else {
        return;
    };
    let mut command = Command::new("osascript", &["-e", &iterm_script(tty)], SCRIPT_MS);
    command.delay_ms = TAB_DELAY_MS;
    run(&command);
}

/// Picks the tmux pane, window and session the agent runs in. `tmux` is the program's path.
pub fn tmux_pane(target: &Target, tmux: &str, run: Run) {
    let chain = &target.chain;
    if chain.len() < 2 {
        return;
    }
    let list = join(&chain[..chain.len().min(LOOK_AT)], ",");
    let out = run(&Command::new(
        "ps",
        &["-o", "pid=,comm=", "-p", &list],
        QUICK_MS,
    ));
    if !out.ok || out.stdout.is_empty() {
        return;
    }
    let servers: Vec<u32> = parse_comms(&out.stdout)
        .into_iter()
        .filter(|(_, comm)| is_tmux(comm))
        .map(|(pid, _)| pid)
        .collect();
    // A pane's shell comes just before its server in the chain.
    let shells: Vec<u32> = chain
        .windows(2)
        .filter(|pair| servers.contains(&pair[1]) && !servers.contains(&pair[0]))
        .map(|pair| pair[0])
        .collect();
    if shells.is_empty() {
        return;
    }
    let socket = socket_args(target.tmux_socket.as_deref());
    let with = |args: &[&str]| -> Vec<String> {
        socket
            .iter()
            .map(String::as_str)
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect()
    };
    let format = "#{pane_pid} #{window_id} #{pane_id} #{session_name}";
    let panes = Command {
        args: with(&["list-panes", "-a", "-F", format]),
        ..Command::new(tmux, &[], QUICK_MS)
    };
    let panes = run(&panes);
    if !panes.ok {
        return;
    }
    let Some((window, pane, session)) = find_pane(&panes.stdout, &shells) else {
        return;
    };
    let mut switch = vec!["switch-client"];
    if let Some(client) = &target.tmux_client {
        switch.extend(["-c", client.as_str()]);
    }
    switch.extend(["-t", session.as_str()]);
    let steps = [
        switch,
        vec!["select-window", "-t", window.as_str()],
        vec!["select-pane", "-t", pane.as_str()],
    ];
    for (at, step) in steps.iter().enumerate() {
        let command = Command {
            args: with(step),
            delay_ms: if at == 0 { TAB_DELAY_MS } else { 0 },
            ..Command::new(tmux, &[], QUICK_MS)
        };
        if !run(&command).ok {
            return;
        }
    }
}

/// `tmux list-clients -F "#{client_pid}\t#{client_tty}"`: each client's pid and name.
pub fn tmux_clients(out: &str) -> Vec<(u32, Option<String>)> {
    out.lines()
        .filter_map(|line| {
            let (pid, name) = line.split_once('\t').unwrap_or((line, ""));
            let pid: u32 = pid.trim().parse().ok().filter(|pid| *pid > 1)?;
            Some((pid, tmux_client(name)))
        })
        .collect()
}

/// The command that lists the clients attached to `pane`.
pub fn tmux_clients_command(tmux: &str, socket: Option<&str>, pane: &str) -> Command {
    let mut args = socket_args(socket);
    let format = "#{client_pid}\t#{client_tty}";
    args.extend(["list-clients", "-t", pane, "-F", format].map(str::to_owned));
    Command {
        args,
        ..Command::new(tmux, &[], QUICK_MS)
    }
}

fn find_pane(panes: &str, shells: &[u32]) -> Option<(String, String, String)> {
    for shell in shells {
        for line in panes.trim().lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 4 || parts[0].parse::<u32>().ok() != Some(*shell) {
                continue;
            }
            return Some((parts[1].into(), parts[2].into(), parts[3..].join(" ")));
        }
    }
    None
}

/// The outermost app bundle a program lives in, as `/Applications/X.app`.
pub fn bundle_of(comm: &str) -> Option<&str> {
    let text = comm.trim();
    if !text.starts_with('/') {
        return None;
    }
    let at = text.find(".app/Contents/").filter(|at| *at > 0)?;
    Some(&text[..at + 4])
}

/// The first real terminal device in `ps -o pid=,tty=`.
pub fn first_tty(ps: &str) -> Option<&str> {
    ps.trim().split('\n').find_map(|line| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let tty = *parts.last()?;
        (parts.len() >= 2 && tty != "??" && tty != "?").then_some(tty)
    })
}

/// The tmux server or client named in a session's request: a socket path, or a name for `-L`.
pub fn tmux_socket(value: &str) -> Option<String> {
    let text = value.trim();
    if text.is_empty() || text.len() > 4096 || text.contains(['\0', '\r', '\n']) {
        return None;
    }
    if text.starts_with('/') {
        return Some(text.into());
    }
    let named = text.len() <= 64 && text.chars().all(|c| is_word(c) || ".-".contains(c));
    (text != "default" && named).then(|| text.into())
}

/// The socket path in `$TMUX`, which is `<socket>,<server pid>,<session>`.
pub fn tmux_socket_from_env(tmux: &str) -> Option<String> {
    let text = tmux.split(',').next()?.trim();
    let fine = !text.is_empty() && text.len() <= 4096 && text.starts_with('/');
    (fine && !text.contains(['\0', '\r', '\n'])).then(|| text.into())
}

/// A tmux client's name, such as its tty.
pub fn tmux_client(value: &str) -> Option<String> {
    let text = value.trim();
    let fine = !text.is_empty() && text.len() <= 256 && !text.starts_with('-');
    (fine && text.chars().all(|c| is_word(c) || "./:-".contains(c))).then(|| text.into())
}

fn socket_args(socket: Option<&str>) -> Vec<String> {
    match socket {
        Some(path) if path.starts_with('/') => vec!["-S".into(), path.into()],
        Some(name) if name != "default" => vec!["-L".into(), name.into()],
        _ => Vec::new(),
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_device_name(tty: &str) -> bool {
    tty.chars().all(|c| c.is_ascii_alphanumeric())
}

fn is_tmux(comm: &str) -> bool {
    base_name(comm).to_lowercase() == "tmux" || comm.starts_with("tmux: ")
}

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn parse_comms(ps: &str) -> Vec<(u32, &str)> {
    ps.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let (pid, comm) = line.split_once(char::is_whitespace)?;
            let comm = comm.trim_start();
            let pid = pid.parse().ok()?;
            (!comm.is_empty()).then_some((pid, comm))
        })
        .collect()
}

fn join(pids: &[u32], with: &str) -> String {
    pids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(with)
}

fn system_events_script(pids: &[u32]) -> String {
    let pids = join(pids, ", ");
    format!(
        "\n    tell application \"System Events\"\
         \n      repeat with targetPid in {{{pids}}}\
         \n        set pidValue to contents of targetPid\
         \n        set pList to every process whose unix id is pidValue\
         \n        if (count of pList) > 0 then\
         \n          set frontmost of item 1 of pList to true\
         \n          return \"ok\"\
         \n        end if\
         \n      end repeat\
         \n    end tell\
         \n    return \"no-gui-process\""
    )
}

fn iterm_script(tty: &str) -> String {
    format!(
        "\n        tell application \"iTerm2\"\
         \n          repeat with w in windows\
         \n            repeat with t in tabs of w\
         \n              repeat with s in sessions of t\
         \n                if tty of s ends with \"{tty}\" then\
         \n                  select t\
         \n                  select w\
         \n                  return \"ok\"\
         \n                end if\
         \n              end repeat\
         \n            end repeat\
         \n          end repeat\
         \n        end tell"
    )
}

/// What became of a request.
#[derive(Debug, PartialEq, Eq)]
pub enum Submit<T> {
    /// Start it now, and call [`Gate::finished`] when it is done.
    Run(T),
    /// It waits for the one running, or for the cooldown; it replaces any other waiting.
    Queued,
    /// The same as the last one, too soon.
    Dropped,
}

/// One focus at a time, at most one waiting, and the same one not again within [`THROTTLE_MS`].
#[derive(Debug)]
pub struct Gate<T> {
    last_at: Option<u64>,
    last_key: Option<String>,
    running: bool,
    waiting: Option<(String, T)>,
}

impl<T> Default for Gate<T> {
    fn default() -> Self {
        Self {
            last_at: None,
            last_key: None,
            running: false,
            waiting: None,
        }
    }
}

impl<T> Gate<T> {
    pub fn request(&mut self, key: &str, item: T, now_ms: u64) -> Submit<T> {
        let cooling = self.cooling(now_ms);
        if cooling && self.last_key.as_deref() == Some(key) {
            return Submit::Dropped;
        }
        if self.running || cooling {
            self.waiting = Some((key.into(), item));
            return Submit::Queued;
        }
        self.waiting = None;
        self.start(key.into(), now_ms);
        Submit::Run(item)
    }

    /// The one running is done; returns the next to start, if it may start now.
    pub fn finished(&mut self, now_ms: u64) -> Option<T> {
        self.running = false;
        self.due(now_ms)
    }

    /// The one waiting, if its time has come.
    pub fn due(&mut self, now_ms: u64) -> Option<T> {
        if self.running || self.cooling(now_ms) {
            return None;
        }
        let (key, item) = self.waiting.take()?;
        self.start(key, now_ms);
        Some(item)
    }

    /// When to call [`Gate::due`]; `None` while nothing waits or one is running.
    pub fn wake_at(&self) -> Option<u64> {
        if self.running || self.waiting.is_none() {
            return None;
        }
        Some(self.last_at.map_or(0, |at| at + THROTTLE_MS))
    }

    fn cooling(&self, now_ms: u64) -> bool {
        self.last_at
            .is_some_and(|at| now_ms.saturating_sub(at) < THROTTLE_MS)
    }

    fn start(&mut self, key: String, now_ms: u64) {
        self.running = true;
        self.last_at = Some(now_ms);
        self.last_key = Some(key);
    }
}
