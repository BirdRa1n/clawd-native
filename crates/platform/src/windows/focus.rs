//! Bringing a session's terminal to the front, as the original's `focus.js` does on Windows:
//! the window of the terminal or editor the agent runs in, picked by the folder in its title
//! when there are several. When it cannot tell them apart, nothing moves.

use super::process::{read_process, short_name};
use super::system::class_of;
use clawd_core::focus::{SupersetHome, TAB_DELAY_MS, Target};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE, SetForegroundWindow,
    ShowWindowAsync,
};
use windows_sys::core::BOOL;

const TERMINAL_WINDOW: &str = "CASCADIA_HOSTING_WINDOW_CLASS";
/// Programs with many sessions behind one process, told apart by the title.
const TERMINALS: [&str; 2] = ["windowsterminal", "windowsterminalpreview"];
const EDITORS: [&str; 5] = [
    "code",
    "code - insiders",
    "cursor",
    "windsurf",
    "antigravity",
];

/// A window on the screen.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    window: isize,
    pid: u32,
    title: String,
    /// Of Windows Terminal.
    terminal: bool,
    /// Belongs to another window, as a dialog does.
    owned: bool,
}

/// Every window shown, the one in front first.
fn windows() -> Vec<Seen> {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the list below, alive through the enumeration, and the buffer has
        // the size given.
        unsafe {
            if IsWindowVisible(window) != 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(window, &mut pid);
                let mut title = [0_u16; 512];
                let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
                (*(found as *mut Vec<Seen>)).push(Seen {
                    window: window as isize,
                    pid,
                    title: String::from_utf16_lossy(&title[..length.max(0) as usize]),
                    terminal: class_of(window) == TERMINAL_WINDOW,
                    owned: !GetWindow(window, GW_OWNER).is_null(),
                });
            }
        }
        1
    }
    let mut found: Vec<Seen> = Vec::new();
    // SAFETY: the callback only uses the list, which lives through the call.
    unsafe { EnumWindows(Some(each), (&raw mut found) as LPARAM) };
    found
}

/// Of one process, only the windows that can be the main one.
fn main_windows(seen: &[Seen], pid: u32) -> Vec<&Seen> {
    let own: Vec<&Seen> = seen.iter().filter(|it| it.pid == pid).collect();
    let ways: [fn(&Seen) -> bool; 5] = [
        |it| it.terminal,
        |it| !it.owned && !it.title.is_empty(),
        |it| !it.title.is_empty(),
        |it| !it.owned,
        |_| true,
    ];
    let mut ways = ways.iter().map(|way| {
        let kept = own.iter().copied().filter(|it| way(it));
        kept.collect::<Vec<_>>()
    });
    ways.find(|kept| !kept.is_empty()).unwrap_or_default()
}

fn titled<'a>(seen: &[&'a Seen], names: &[String]) -> Vec<&'a Seen> {
    let names: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    let fits = |it: &&&Seen| {
        let title = it.title.to_lowercase();
        names.iter().any(|name| title.contains(name))
    };
    seen.iter().filter(fits).copied().collect()
}

fn only<'a>(seen: &[&'a Seen]) -> Option<&'a Seen> {
    match seen {
        [one] => Some(one),
        _ => None,
    }
}

/// The window to bring forward. `chain` goes from the terminal's process to the others around
/// the agent, with the names of their programs; `names` are the folder's, deepest first, and
/// `agents` what an agent calls its own title.
fn pick(
    seen: &[Seen],
    chain: &[(u32, String)],
    names: &[String],
    agents: &[String],
) -> Option<isize> {
    let all: Vec<String> = names.iter().chain(agents).cloned().collect();
    for (pid, program) in chain {
        let own = main_windows(seen, *pid);
        let Some(first) = own.first() else { continue };
        let named = if TERMINALS.contains(&program.as_str()) {
            titled(&own, &all)
        } else if EDITORS.contains(&program.as_str()) {
            titled(&own, names)
        } else {
            return Some(first.window);
        };
        let found = if named.is_empty() {
            only(&own)
        } else {
            only(&named)
        };
        return found.map(|it| it.window);
    }
    // Windows Terminal can show a shell that another program started.
    let own: Vec<&Seen> = seen.iter().filter(|it| it.terminal).collect();
    let named = titled(&own, &all);
    let found = if named.is_empty() {
        only(&own)
    } else {
        only(&named)
    };
    found.map(|it| it.window)
}

/// The names of the session's folder and the two around it, deepest first.
fn folder_names(folder: Option<&str>) -> Vec<String> {
    let parts = folder.unwrap_or_default().split(['/', '\\']);
    let mut parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    if parts.first().is_some_and(|first| first.ends_with(':')) {
        parts.remove(0);
    }
    parts
        .iter()
        .rev()
        .take(3)
        .map(|part| (*part).into())
        .collect()
}

pub(super) fn bring_forward(window: isize) {
    let window = window as HWND;
    // SAFETY: calls about a window that only fail when it is gone; the inputs live through
    // theirs, with their size.
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindowAsync(window, SW_RESTORE);
        }
        if SetForegroundWindow(window) != 0 && GetForegroundWindow() == window {
            return;
        }
        // Windows only lets the program with the last key press do it. This key means nothing.
        let key = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0xE8,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let keys = [key(0), key(KEYEVENTF_KEYUP)];
        SendInput(2, keys.as_ptr(), size_of::<INPUT>() as i32);
        SetForegroundWindow(window);
    }
}

/// Brings the session's terminal forward, then its tab in an editor. `raised` runs once the raise
/// is done, on another thread.
pub fn focus(target: Target, _tmux: Option<PathBuf>, raised: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        let mut chain: Vec<(u32, String)> = Vec::new();
        for pid in [target.source].iter().chain(target.chain()) {
            if chain.iter().all(|(own, _)| own != pid)
                && let Some(process) = read_process(*pid)
            {
                chain.push((*pid, short_name(&process.args[0])));
            }
        }
        let names = folder_names(target.cwd.as_deref());
        let agents = if chain.iter().any(|(_, program)| program.contains("codex")) {
            vec!["codex".to_owned()]
        } else {
            vec!["claude".to_owned()]
        };
        if let Some(window) = pick(&windows(), &chain, &names, &agents) {
            bring_forward(window);
        }
        raised();
        if chain
            .iter()
            .any(|(_, program)| EDITORS.contains(&program.as_str()))
        {
            thread::sleep(Duration::from_millis(TAB_DELAY_MS));
            editor_tab(target.chain());
        }
    });
}

/// Asks the original's editor extension, if one of the editor's windows has it, for the tab with
/// one of these processes. Its windows listen on five ports of this computer.
fn editor_tab(chain: &[u32]) {
    let pids: Vec<String> = chain.iter().map(u32::to_string).collect();
    let body = format!("{{\"pids\":[{}]}}", pids.join(","));
    for port in 23456..=23460 {
        let quick = Duration::from_millis(300);
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let Ok(mut stream) = TcpStream::connect_timeout(&address, quick) else {
            continue;
        };
        let _ = stream.set_read_timeout(Some(quick));
        let request = format!(
            "POST /focus-tab HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\
             \r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        if stream.write_all(request.as_bytes()).is_ok() {
            let _ = stream.read(&mut [0; 256]);
        }
    }
}

/// There is no tmux for Windows.
pub fn tmux_program(_home: Option<&Path>) -> Option<PathBuf> {
    None
}

pub fn tmux_clients(
    _tmux: &Path,
    _socket: Option<&str>,
    _pane: &str,
) -> Vec<(u32, Option<String>)> {
    Vec::new()
}

/// Superset is only made for macOS.
pub fn superset_homes(_home: &Path) -> Vec<SupersetHome> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(window: isize, pid: u32, title: &str) -> Seen {
        Seen {
            window,
            pid,
            title: title.into(),
            terminal: false,
            owned: false,
        }
    }

    fn terminal(window: isize, pid: u32, title: &str) -> Seen {
        Seen {
            terminal: true,
            ..seen(window, pid, title)
        }
    }

    fn chain(chain: &[(u32, &str)]) -> Vec<(u32, String)> {
        chain
            .iter()
            .map(|(pid, name)| (*pid, (*name).into()))
            .collect()
    }

    const FOLDER: &str = r"E:\Github\clawd-native\crates";

    fn picked(windows: &[Seen], around: &[(u32, &str)]) -> Option<isize> {
        let names = folder_names(Some(FOLDER));
        pick(windows, &chain(around), &names, &["claude".into()])
    }

    #[test]
    fn the_folder_gives_three_names_at_most() {
        assert_eq!(
            folder_names(Some(FOLDER)),
            ["crates", "clawd-native", "Github"]
        );
        assert_eq!(folder_names(Some(r"C:\one")), ["one"]);
        assert_eq!(folder_names(Some("/home/a")), ["a", "home"]);
        assert!(folder_names(None).is_empty());
    }

    #[test]
    fn a_plain_terminal_shows_its_main_window() {
        let dialog = Seen {
            owned: true,
            ..seen(1, 5, "Find")
        };
        let windows = [
            dialog,
            seen(2, 5, ""),
            seen(3, 5, "C:\\"),
            seen(4, 6, "Other"),
        ];
        assert_eq!(picked(&windows, &[(9, "claude"), (5, "cmd")]), Some(3));
        assert_eq!(picked(&windows, &[(9, "claude")]), None);
    }

    #[test]
    fn windows_terminal_goes_by_the_title() {
        let around = [(5, "windowsterminal")];
        let one = terminal(1, 5, "clawd-native");
        let two = terminal(2, 5, "PowerShell");
        assert_eq!(picked(&[two.clone(), one.clone()], &around), Some(1));
        assert_eq!(picked(std::slice::from_ref(&two), &around), Some(2));
        // Two that fit, or two that do not: it cannot know.
        assert_eq!(
            picked(&[one.clone(), terminal(3, 5, "Claude")], &around),
            None
        );
        assert_eq!(picked(&[two.clone(), terminal(3, 5, "cmd")], &around), None);
        // A shell started elsewhere that Windows Terminal shows.
        assert_eq!(picked(&[two, one], &[(8, "cmd")]), Some(1));
    }

    #[test]
    fn an_editor_goes_by_the_folder_only() {
        let around = [(7, "node"), (5, "code")];
        let one = seen(1, 5, "main.rs - clawd-native - Visual Studio Code");
        let two = seen(2, 5, "claude - other - Visual Studio Code");
        assert_eq!(picked(&[two.clone(), one], &around), Some(1));
        assert_eq!(picked(std::slice::from_ref(&two), &around), Some(2));
        assert_eq!(picked(&[two.clone(), seen(3, 5, "x")], &around), None);
    }
}
