//! What the installed program has: its drawings beside it, a place among what starts with
//! Windows, and the addresses that open it.

use super::main_loop::{Listener, MainThreadMarker, Told, listen};
use super::registry;
use std::path::PathBuf;

/// The folder beside the program with its drawings, when it was packaged.
pub fn bundle_resources() -> Option<PathBuf> {
    let resources = std::env::current_exe().ok()?.with_file_name("resources");
    resources.join("themes").is_dir().then_some(resources)
}

pub(super) const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager and Settings say which of them are off.
pub(super) const APPROVED: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
pub(super) const NAME: &str = "Clawd Native";

fn command() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", program.display()))
}

/// Whether Windows starts the app when the owner signs in.
pub fn opens_at_login() -> bool {
    let ours = registry::read_text(RUN, NAME).is_some_and(|run| Some(run) == command());
    // An odd first byte is off.
    let off = registry::read_bytes(APPROVED, NAME)
        .is_some_and(|state| state.first().is_some_and(|first| first % 2 == 1));
    ours && !off
}

pub fn set_opens_at_login(on: bool) -> Result<(), String> {
    if !on {
        registry::delete_value(RUN, NAME);
        return Ok(());
    }
    let command = command().ok_or("the program's own file was not found")?;
    if !registry::write_text(RUN, NAME, &command) {
        return Err("Windows did not take it".into());
    }
    registry::delete_value(APPROVED, NAME);
    if opens_at_login() {
        Ok(())
    } else {
        Err("Windows wants it allowed in Settings › Apps › Startup".into())
    }
}

/// Windows have their own buttons in the taskbar.
pub fn show_in_dock(_mtm: MainThreadMarker, _on: bool) {}

pub(super) const SCHEME: &str = r"Software\Classes\clawd";

/// Makes `clawd://` addresses open the packaged program, unless another one that is still there
/// has them.
fn take_addresses() {
    let Some(ours) = command().filter(|_| bundle_resources().is_some()) else {
        return;
    };
    let open = format!(r"{SCHEME}\shell\open\command");
    let wanted = format!("{ours} \"%1\"");
    if let Some(theirs) = registry::read_text(&open, "") {
        let program = theirs
            .strip_prefix('"')
            .and_then(|rest| rest.split('"').next());
        let there = program.is_some_and(|program| std::path::Path::new(program).is_file());
        if theirs == wanted || there {
            return;
        }
    }
    registry::write_text(SCHEME, "", "URL:Codex Pet import");
    registry::write_text(SCHEME, "URL Protocol", "");
    registry::write_text(&open, "", &wanted);
}

/// Calls back when the owner opens the running app again, and when one of its addresses
/// (`clawd://`) is opened.
pub struct ReopenMonitor {
    _listener: Listener,
}

impl ReopenMonitor {
    pub fn new(
        mtm: MainThreadMarker,
        on_reopen: impl Fn() + 'static,
        on_link: impl Fn(String) + 'static,
    ) -> Self {
        take_addresses();
        let hear = move |told: &Told| match told {
            Told::Opened(None) => on_reopen(),
            Told::Opened(Some(link)) => on_link(link.clone()),
            _ => {}
        };
        Self {
            _listener: listen(mtm, hear),
        }
    }
}

/// Calls back when an installer asks the running app to close, so that its files can change.
pub struct LeaveMonitor {
    _listener: Listener,
}

impl LeaveMonitor {
    pub fn new(mtm: MainThreadMarker, on_leave: impl Fn() + 'static) -> Self {
        let hear = move |told: &Told| {
            if *told == Told::Leave {
                on_leave();
            }
        };
        Self {
            _listener: listen(mtm, hear),
        }
    }
}
