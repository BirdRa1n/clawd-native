use platform::{Owner, Process, find_owner};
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
            headless: false
        }
    );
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
            headless: true
        }
    );
    let other = owner(&[(40, 1, &["node", "server.js", "--print"])]);
    assert_eq!(
        other,
        Owner {
            agent: None,
            source: Some(40),
            headless: false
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
            headless: false
        }
    );
    let looped = owner(&[(40, 30, &["a"]), (30, 40, &["b"])]);
    assert_eq!(looped.agent, None);
    let gone = find_owner(40, |_| None);
    assert_eq!(
        gone,
        Owner {
            agent: None,
            source: None,
            headless: false
        }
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
