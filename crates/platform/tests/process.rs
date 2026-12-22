use platform::{Owner, Process, find_owner, find_owner_of};
use std::collections::HashMap;

fn owner(chain: &[(u32, u32, &[&str])]) -> Owner {
    let processes: HashMap<u32, Process> = chain
        .iter()
        .map(|(pid, parent, args)| {
            let args = args.iter().map(ToString::to_string).collect();
            (
                *pid,
                Process {
                    parent: *parent,
                    args,
                },
            )
        })
        .collect();
    find_owner(chain[0].0, |pid| processes.get(&pid).cloned())
}

#[test]
fn finds_the_agent_and_the_terminal() {
    let found = owner(&[
        (50, 40, &["/bin/sh", "-c", "node hook"]),
        (40, 30, &["claude", "--continue"]),
        (30, 20, &["-zsh"]),
        (20, 10, &["login", "-p"]),
        (10, 1, &["/Applications/iTerm.app/Contents/MacOS/iTerm2"]),
        (1, 0, &["/sbin/launchd"]),
    ]);
    assert_eq!(
        found,
        Owner {
            agent: Some(40),
            source: Some(10),
            headless: false,
            chain: vec![50, 40, 30, 20, 10],
            terminal: true,
        }
    );
}

#[test]
fn finds_the_agent_and_the_terminal_on_windows() {
    let found = owner(&[
        (50, 40, &[r"C:\Program Files\nodejs\node.exe", "hook.js"]),
        (
            40,
            30,
            &[r"C:\Users\me\.local\bin\claude.exe", "--continue"],
        ),
        (
            30,
            20,
            &[r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"],
        ),
        (20, 10, &["WindowsTerminal.exe"]),
        (10, 4, &[r"C:\Windows\explorer.exe"]),
    ]);
    assert_eq!(
        found,
        Owner {
            agent: Some(40),
            source: Some(20),
            headless: false,
            chain: vec![50, 40, 30, 20],
            terminal: true,
        }
    );
    let read = |pid: u32| {
        let args = vec![r"C:\x\My Tool.exe".to_owned()];
        (pid == 40).then_some(Process { parent: 0, args })
    };
    for name in ["My Tool.exe", "my tool"] {
        let found = platform::find_owner_of(40, &[name.to_owned()], read);
        assert_eq!(found.agent, Some(40), "{name}");
    }
}

#[test]
fn finds_claude_installed_with_npm() {
    let script = "/usr/lib/node_modules/@anthropic-ai/claude-code/cli.js";
    let found = owner(&[
        (40, 10, &["/opt/homebrew/bin/node", script, "-p", "hi"]),
        (10, 1, &["/x/Terminal"]),
    ]);
    assert_eq!(
        found,
        Owner {
            agent: Some(40),
            source: Some(10),
            headless: true,
            chain: vec![40, 10],
            terminal: true,
        }
    );
    let other = owner(&[(40, 1, &["node", "server.js", "--print"])]);
    assert_eq!(
        other,
        Owner {
            agent: None,
            source: Some(40),
            headless: false,
            chain: vec![40],
            terminal: false,
        }
    );
}

#[test]
fn print_only_counts_for_the_agent() {
    assert!(owner(&[(40, 1, &["claude", "--print"])]).headless);
    assert!(
        !owner(&[
            (40, 30, &["claude", "fix -p please"]),
            (30, 1, &["tool", "-p"])
        ])
        .headless
    );
}

#[test]
fn without_a_known_terminal_takes_the_outermost() {
    let found = owner(&[
        (40, 30, &["claude"]),
        (30, 20, &["-zsh"]),
        (20, 1, &["/x/SomeTerminal"]),
    ]);
    assert_eq!(found.source, Some(20));
}

#[test]
fn survives_gaps_and_loops() {
    let found = owner(&[(40, 30, &["claude"])]);
    assert_eq!(
        found,
        Owner {
            agent: Some(40),
            source: Some(40),
            headless: false,
            chain: vec![40],
            terminal: false,
        }
    );
    let looped = owner(&[(40, 30, &["a"]), (30, 40, &["b"])]);
    assert_eq!(looped.agent, None);
    let gone = find_owner(40, |_| None);
    assert_eq!(gone, Owner::default());
}

fn table(rows: &[(u32, u32, &[&str])]) -> HashMap<u32, Process> {
    rows.iter()
        .map(|(pid, parent, args)| {
            let args = args.iter().map(ToString::to_string).collect();
            (
                *pid,
                Process {
                    parent: *parent,
                    args,
                },
            )
        })
        .collect()
}

#[test]
fn reaches_the_terminal_through_tmux() {
    // The pane's shell hangs from the tmux server; the client runs in the terminal.
    let processes = table(&[
        (50, 40, &["/bin/sh", "-c", "node hook"]),
        (40, 30, &["claude"]),
        (30, 20, &["-zsh"]),
        (20, 1, &["tmux"]),
        (70, 60, &["tmux", "attach"]),
        (60, 55, &["-zsh"]),
        (55, 10, &["login", "-pf", "me"]),
        (
            10,
            1,
            &["/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal"],
        ),
        (90, 1, &["tmux", "attach"]),
    ]);
    let read = |pid| processes.get(&pid).cloned();
    let mut owner = find_owner(50, read);
    assert_eq!((owner.source, owner.terminal), (Some(20), false));
    // A client that leads to no terminal is passed over.
    let clients = [
        (90, Some("/dev/ttys009".into())),
        (70, Some("/dev/ttys004".into())),
    ];
    let client = owner.through_tmux(20, &clients, read);
    assert_eq!(client.as_deref(), Some("/dev/ttys004"));
    assert_eq!(owner.source, Some(10));
    assert!(owner.terminal);
    assert_eq!(owner.chain, [50, 40, 30, 20, 70, 60, 55, 10]);
}

#[test]
fn tmux_is_only_asked_when_the_walk_ends_there() {
    let processes = table(&[
        (40, 30, &["claude"]),
        (30, 20, &["-zsh"]),
        (20, 1, &["tmux"]),
        (70, 10, &["tmux", "attach"]),
        (10, 1, &["/x/iTerm2"]),
    ]);
    let read = |pid| processes.get(&pid).cloned();
    let mut owner = find_owner(40, read);
    let clients = [(70, None)];
    // Another server, not the one the walk reached.
    assert_eq!(owner.through_tmux(99, &clients, read), None);
    assert_eq!(owner.source, Some(20));
    // Four steps at most from the client.
    let far = table(&[
        (40, 20, &["claude"]),
        (20, 1, &["tmux"]),
        (75, 74, &["tmux"]),
        (74, 73, &["a"]),
        (73, 72, &["b"]),
        (72, 71, &["c"]),
        (71, 1, &["/x/iTerm2"]),
    ]);
    let read = |pid| far.get(&pid).cloned();
    let mut owner = find_owner(40, read);
    assert_eq!(owner.through_tmux(20, &[(75, None)], read), None);
    assert_eq!(owner.chain, [40, 20]);
    // Already in a terminal: nothing to do.
    let mut inside = find_owner(70, |pid| processes.get(&pid).cloned());
    assert!(inside.terminal);
    assert_eq!(
        inside.through_tmux(70, &clients, |pid| processes.get(&pid).cloned()),
        None
    );
}

#[cfg(target_os = "macos")]
#[test]
fn reads_real_processes() {
    use platform::macos::read_process;
    let me = std::process::id();
    let process = read_process(me).expect("this process");
    assert_eq!(process.args, std::env::args().collect::<Vec<_>>());
    assert_eq!(process.parent, std::os::unix::process::parent_id());
    // Belongs to another user, so its arguments are secret, but not its name.
    assert_eq!(read_process(1).expect("launchd").args, ["launchd"]);
    assert!(read_process(u32::MAX).is_none());
}

#[test]
fn finds_another_agent_by_its_names() {
    let processes: HashMap<u32, Process> = [
        (50, 40, vec!["/bin/sh", "-c", "node hook"]),
        (
            40,
            35,
            vec![
                "node",
                "/usr/local/lib/node_modules/@google/gemini-cli/gemini",
            ],
        ),
        (35, 30, vec!["/opt/homebrew/bin/Gemini"]),
        (30, 10, vec!["-zsh"]),
        (
            10,
            1,
            vec!["/Applications/Ghostty.app/Contents/MacOS/ghostty"],
        ),
    ]
    .into_iter()
    .map(|(pid, parent, args)| {
        let args = args.into_iter().map(str::to_owned).collect();
        (pid, Process { parent, args })
    })
    .collect();
    let read = |pid: u32| processes.get(&pid).cloned();
    let names = ["gemini".to_owned()];
    let found = find_owner_of(50, &names, read);
    // The program itself, not node running a script of another name.
    assert_eq!(found.agent, Some(35));
    assert_eq!(found.source, Some(10));
    assert!(found.terminal);
    // Claude Code's rule does not take it.
    assert_eq!(find_owner(50, read).agent, None);
    assert_eq!(find_owner_of(50, &[], read).agent, None);
}

#[test]
fn reaches_the_terminal_through_herdr() {
    let inside = [
        (40, 20, &["claude"][..]),
        (20, 1, &["/opt/homebrew/bin/herdr", "server"]),
    ];
    let row = |pid, parent, path: &str| (pid, parent, path.to_owned());
    let mut all = vec![
        row(20, 1, "/opt/homebrew/bin/herdr"),
        row(70, 60, "herdr"),
        row(60, 10, "-zsh"),
        row(10, 1, "/Applications/iTerm.app/Contents/MacOS/iTerm2"),
        row(90, 1, "herdr"),
    ];
    let mut found = owner(&inside);
    assert!(found.through_herdr(&all));
    assert_eq!((found.source, found.terminal), (Some(10), true));
    assert_eq!(found.chain, [40, 20, 70, 60, 10]);
    // Two windows of one terminal: only the terminal is known.
    all.push(row(71, 10, "herdr"));
    let mut found = owner(&inside);
    assert!(found.through_herdr(&all));
    assert_eq!(found.chain, [40, 20, 10]);
    // In two terminals, neither.
    all.push(row(72, 11, "herdr"));
    all.push(row(11, 1, "/x/ghostty"));
    let mut found = owner(&inside);
    assert!(!found.through_herdr(&all));
    assert_eq!(found.source, Some(20));
    // A session outside herdr stays as it is.
    let mut found = owner(&[(40, 1, &["claude"])]);
    assert!(!found.through_herdr(&all));
}

#[test]
fn another_agents_profile_is_not_print() {
    let read = |pid| {
        (pid == 40).then(|| Process {
            parent: 1,
            args: ["codex", "-p", "work"].map(str::to_owned).to_vec(),
        })
    };
    let found = find_owner_of(40, &["codex".into()], read);
    assert_eq!((found.agent, found.headless), (Some(40), false));
}
