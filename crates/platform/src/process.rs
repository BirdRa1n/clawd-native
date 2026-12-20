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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub parent: u32,
    /// The program first.
    pub args: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Owner {
    /// Claude Code.
    pub agent: Option<u32>,
    /// The terminal or the outermost app around it.
    pub source: Option<u32>,
    /// Runs without a window, as `claude -p`.
    pub headless: bool,
}

/// Walks up from `pid`. `read` returns `None` for a process that is gone.
pub fn find_owner(pid: u32, read: impl Fn(u32) -> Option<Process>) -> Owner {
    let mut owner = Owner::default();
    let (mut pid, mut outermost, mut terminal) = (pid, None, None);
    for _ in 0..MAX_DEPTH {
        let Some(process) = read(pid).filter(|_| pid > 1) else {
            break;
        };
        let name = name(&process.args);
        if owner.agent.is_none() && is_claude(&name, &process.args) {
            owner.agent = Some(pid);
            let mut args = process.args.iter();
            owner.headless = args.any(|arg| arg == "-p" || arg == "--print");
        }
        if TERMINALS.contains(&name.as_str()) {
            terminal = Some(pid);
        }
        outermost = Some(pid);
        pid = process.parent;
    }
    owner.source = terminal.or(outermost);
    owner
}

/// The name it was started with. The file can be called otherwise, such as `2.1.280`.
fn name(args: &[String]) -> String {
    let program = args.first().map_or("", String::as_str);
    program
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

fn is_claude(name: &str, args: &[String]) -> bool {
    let is_script = |arg: &String| arg.contains("@anthropic-ai") || arg.contains("claude-code");
    name == "claude" || (name == "node" && args.iter().any(is_script))
}
