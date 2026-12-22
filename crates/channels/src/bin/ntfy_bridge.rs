//! `clawd-ntfy-bridge --topic <t> --agent-id <id> [--server <url>]`, with `NTFY_TOKEN` for a
//! protected topic. Forwards an ntfy topic's `clawd-<state>` messages to the running app.

use channels::ntfy::{Bridge, IDLE, parse_args, post_state, validate};
use std::sync::atomic::AtomicBool;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = parse_args(&args, |name| std::env::var(name).ok());
    if options.help {
        println!(
            "usage: clawd-ntfy-bridge --topic <t> --agent-id <id> [--server <url>] (NTFY_TOKEN for auth)"
        );
        return;
    }
    if let Err(error) = validate(&options) {
        eprintln!("{error}");
        std::process::exit(2);
    }
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        eprintln!("HOME is not set");
        std::process::exit(2);
    };
    let stop = AtomicBool::new(false);
    let bridge = Bridge {
        home: &home,
        log: &|line| println!("{line}"),
        forward: &post_state,
        idle: IDLE,
        stop: &stop,
    };
    if bridge.run(&options).is_err() {
        // Never the error itself: it could name the private topic.
        eprintln!("ntfy bridge stopped unexpectedly");
        std::process::exit(1);
    }
}
