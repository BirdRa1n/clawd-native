//! Which agent and terminal a hook belongs to.

const MAX_DEPTH: usize = 8;
const TERMINALS: [&str; 9] = [
    "terminal",
    "iterm2",
    "alacritty",
    "wezterm-gui",
    "kitty",
    "hyper",
    "tabby",
    "warp",
    "ghostty",
];

/// On Windows, as the original. The outermost one counts, so a shell only without a window
/// around it that is known.
const WINDOWS_TERMINALS: [&str; 19] = [
    "windowsterminal",
    "windowsterminalpreview",
    "cmd",
    "powershell",
    "pwsh",
    "conhost",
    "openconsole",
    "code",
    "alacritty",
    "wezterm-gui",
    "mintty",
    "conemu64",
    "conemu",
    "hyper",
    "tabby",
    "antigravity",
    "warp",
    "iterm",
    "ghostty",
];
/// What starts everything on Windows and belongs to no session.
const WINDOWS_ROOTS: [&str; 4] = ["explorer", "services", "winlogon", "svchost"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub parent: u32,
    /// The program first.
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Owner {
    /// Claude Code.
    pub agent: Option<u32>,
    /// The terminal or the outermost app around it.
    pub source: Option<u32>,
    /// Runs without a window, as `claude -p`.
    pub headless: bool,
    /// Every process passed, from the hook up: where to look for tabs and panes.
    pub chain: Vec<u32>,
    /// `source` is a known terminal.
    pub terminal: bool,
}

/// How far up from a tmux client the original looks for its terminal.
const CLIENT_DEPTH: usize = 4;
/// The same from one of herdr's windows.
const HERDR_DEPTH: usize = 6;

impl Owner {
    /// Inside tmux the walk ends at its server. Given the server's pid and the clients attached
    /// to the pane (pid and name), goes on from the first client that runs in a terminal, and
    /// returns that client's name. Does nothing if the walk did not end at that server.
    pub fn through_tmux(
        &mut self,
        server: u32,
        clients: &[(u32, Option<String>)],
        read: impl Fn(u32) -> Option<Process>,
    ) -> Option<String> {
        if self.terminal || server <= 1 || !self.chain.contains(&server) {
            return None;
        }
        for (client, name) in clients.iter().filter(|(pid, _)| *pid > 1) {
            let (mut pid, mut passed) = (*client, Vec::new());
            for _ in 0..CLIENT_DEPTH {
                let Some(process) = read(pid) else { break };
                if TERMINALS.contains(&self::name(&process.args).as_str()) {
                    self.chain.extend(passed);
                    self.chain.push(pid);
                    self.source = Some(pid);
                    self.terminal = true;
                    return name.clone();
                }
                if process.parent <= 1 || process.parent == pid {
                    break;
                }
                passed.push(pid);
                pid = process.parent;
            }
        }
        None
    }

    /// Inside herdr the walk ends at its server, too. Goes on from herdr's own windows, found
    /// among all processes (pid, parent and program). Two windows in different terminals say
    /// nothing about which one shows the pane, so then nothing changes.
    pub fn through_herdr(&mut self, processes: &[(u32, u32, String)]) -> bool {
        let find = |pid: u32| processes.iter().find(|(known, ..)| *known == pid);
        let program = |path: &str| name(&[path.to_owned()]);
        let is_herdr = |pid: &u32| find(*pid).is_some_and(|(_, _, path)| program(path) == "herdr");
        let Some(server) = self.chain.iter().copied().find(is_herdr) else {
            return false;
        };
        if self.terminal {
            return false;
        }
        let mut hosts: Vec<Vec<u32>> = Vec::new();
        for (window, parent, path) in processes {
            if *window == server || *parent <= 1 || program(path) != "herdr" {
                continue;
            }
            let (mut pid, mut passed) = (*window, Vec::new());
            for _ in 0..HERDR_DEPTH {
                let Some((_, parent, path)) = find(pid) else {
                    break;
                };
                passed.push(pid);
                if TERMINALS.contains(&program(path).as_str()) {
                    hosts.push(passed);
                    break;
                }
                if *parent <= 1 || *parent == pid {
                    break;
                }
                pid = *parent;
            }
        }
        let Some(terminal) = hosts.first().and_then(|host| host.last()).copied() else {
            return false;
        };
        if hosts.iter().any(|host| host.last() != Some(&terminal)) {
            return false;
        }
        match hosts.as_slice() {
            [host] => self.chain.extend(host),
            _ => self.chain.push(terminal),
        }
        self.source = Some(terminal);
        self.terminal = true;
        true
    }
}

/// Walks up from `pid` for Claude Code. `read` returns `None` for a process that is gone.
pub fn find_owner(pid: u32, read: impl Fn(u32) -> Option<Process>) -> Owner {
    let mut owner = walk(pid, &is_claude, &read);
    let agent = owner.agent.and_then(read);
    // Only Claude Code's: `-p` is a profile for Codex.
    owner.headless = agent.is_some_and(|agent| {
        let mut args = agent.args.iter();
        args.any(|arg| arg == "-p" || arg == "--print")
    });
    owner
}

/// Walks up from `pid` for an agent whose program has one of these names (as the original's
/// `processNames`, case aside).
pub fn find_owner_of(pid: u32, names: &[String], read: impl Fn(u32) -> Option<Process>) -> Owner {
    let is_agent = |name: &str, _: &[String]| {
        names
            .iter()
            .any(|known| without_exe(&known.to_lowercase()) == name)
    };
    walk(pid, &is_agent, read)
}

fn walk(
    pid: u32,
    is_agent: &dyn Fn(&str, &[String]) -> bool,
    read: impl Fn(u32) -> Option<Process>,
) -> Owner {
    let mut owner = Owner::default();
    let (mut pid, mut outermost, mut terminal) = (pid, None, None);
    for _ in 0..MAX_DEPTH {
        let Some(process) = read(pid).filter(|_| pid > 1) else {
            break;
        };
        let name = name(&process.args);
        let windows = is_exe(&process.args);
        if windows && WINDOWS_ROOTS.contains(&name.as_str()) {
            break;
        }
        if owner.agent.is_none() && is_agent(&name, &process.args) {
            owner.agent = Some(pid);
        }
        let terminals: &[&str] = if windows {
            &WINDOWS_TERMINALS
        } else {
            &TERMINALS
        };
        if terminals.contains(&name.as_str()) {
            terminal = Some(pid);
        }
        owner.chain.push(pid);
        outermost = Some(pid);
        pid = process.parent;
    }
    owner.source = terminal.or(outermost);
    owner.terminal = terminal.is_some();
    owner
}

/// The name it was started with. The file can be called otherwise, such as `2.1.280`.
fn name(args: &[String]) -> String {
    let program = args.first().map_or("", String::as_str);
    let windows = is_exe(args);
    let file = program
        .rsplit(|c| c == '/' || (windows && c == '\\'))
        .next();
    without_exe(&file.unwrap_or_default().to_lowercase()).to_owned()
}

fn without_exe(name: &str) -> &str {
    name.strip_suffix(".exe").unwrap_or(name)
}

/// A program of Windows.
fn is_exe(args: &[String]) -> bool {
    let program = args.first().map(|program| program.to_lowercase());
    program.is_some_and(|program| program.ends_with(".exe"))
}

fn is_claude(name: &str, args: &[String]) -> bool {
    if name != "claude" && name != "node" {
        return false;
    }
    let is_script = |arg: &String| arg.contains("@anthropic-ai") || arg.contains("claude-code");
    name == "claude" || (name == "node" && args.iter().any(is_script))
}
