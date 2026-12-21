//! Brings the terminal of a process forward, as a click on the HUD does, and says what it ran.
//! Usage: cargo run -p platform --example focus -- <pid>

#[cfg(target_os = "macos")]
fn main() {
    use clawd_core::focus::{self, Target};
    use platform::find_owner;
    use platform::macos::{read_process, run_command, tmux_program};

    let pid = std::env::args().nth(1).and_then(|pid| pid.parse().ok());
    let pid = pid.unwrap_or_else(std::os::unix::process::parent_id);
    let owner = find_owner(pid, read_process);
    println!("owner: {owner:?}");
    let Some(source) = owner.source else {
        return println!("nothing to focus");
    };
    let target = Target::new(source, owner.chain, None, None);
    let mut run = |command: &focus::Command| {
        let out = run_command(command);
        let first = command.args.first().map_or("", String::as_str);
        println!("ran {} {first}…: ok={}", command.program, out.ok);
        out
    };
    println!("raise: {:?}", focus::raise(&target, &mut run));
    focus::iterm_tab(&target, &mut run);
    let home = std::env::home_dir();
    if let Some(tmux) = tmux_program(home.as_deref()) {
        focus::tmux_pane(&target, &tmux.to_string_lossy(), &mut run);
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}
