//! The system's own dialogs. Each has a thread of its own, so everything else goes on, and its
//! answer comes back on the main thread.

use super::main_loop::{MainThreadMarker, keep, on_main, take};
use super::window::wide;
use crate::Confirm;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::thread;
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TDF_ALLOW_DIALOG_CANCELLATION,
    TDF_POSITION_RELATIVE_TO_WINDOW,
};
use windows_sys::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
    SHFileOperationW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDCANCEL, IDOK, IDYES, MB_OK, MB_OKCANCEL, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW,
};

/// Asks on another thread, and gives the answer to `react` on this one.
fn ask<T: Send + 'static>(
    question: impl FnOnce() -> T + Send + 'static,
    react: impl FnOnce(T) + 'static,
) {
    let react: Box<dyn FnOnce(T)> = Box::new(react);
    let id = keep(Box::new(react));
    thread::spawn(move || {
        // SAFETY: undone at the end of the thread, which shows the dialog.
        unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
        let answer = question();
        // SAFETY: as above.
        unsafe { CoUninitialize() };
        on_main(move |_| {
            let react = take(id).and_then(|it| it.downcast::<Box<dyn FnOnce(T)>>().ok());
            if let Some(react) = react {
                react(answer);
            }
        });
    });
}

/// Shows a message until the user closes it. Returns at once.
pub fn show_alert(_mtm: MainThreadMarker, title: &str, text: &str) {
    let question = Confirm {
        title: title.to_owned(),
        text: text.to_owned(),
        confirm: String::new(),
        cancel: String::new(),
        checkbox: String::new(),
    };
    ask(move || run_dialog(&question), |_| {});
}

/// Asks, as [`show_alert`] does. `on_answer` gets whether the owner went ahead and whether the
/// box was ticked; it runs once.
pub fn confirm(
    _mtm: MainThreadMarker,
    question: Confirm,
    on_answer: impl FnOnce(bool, bool) + 'static,
) {
    ask(
        move || run_dialog(&question),
        move |(confirmed, ticked)| on_answer(confirmed, ticked),
    );
}

type TaskDialog = unsafe extern "system" fn(
    config: *const TASKDIALOGCONFIG,
    button: *mut i32,
    radio: *mut i32,
    ticked: *mut i32,
) -> i32;

/// Only the newer version of the system's controls has it, which a program asks for in its
/// manifest. Tests have none.
fn task_dialog() -> Option<TaskDialog> {
    // SAFETY: a library of the system, which stays loaded, and a function with this signature.
    unsafe {
        let name = wide("comctl32.dll");
        let library = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if library.is_null() {
            return None;
        }
        let found = GetProcAddress(library, c"TaskDialogIndirect".as_ptr().cast())?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            TaskDialog,
        >(found))
    }
}

fn run_dialog(question: &Confirm) -> (bool, bool) {
    const GO: i32 = 100;
    let texts = [
        &question.title,
        &question.text,
        &question.confirm,
        &question.cancel,
        &question.checkbox,
    ]
    .map(|text| wide(text));
    let [title, text, confirm, cancel, checkbox] = &texts;
    let name = wide("Clawd Native");
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: GO,
            pszButtonText: confirm.as_ptr(),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDCANCEL,
            pszButtonText: cancel.as_ptr(),
        },
    ];
    let asks = !question.confirm.is_empty();
    // SAFETY: every text and the buttons live through the call, which waits for the owner; the
    // rest are places for the results.
    unsafe {
        if let Some(show) = task_dialog() {
            let mut config: TASKDIALOGCONFIG = std::mem::zeroed();
            config.cbSize = size_of::<TASKDIALOGCONFIG>() as u32;
            config.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW;
            config.pszWindowTitle = name.as_ptr();
            config.Anonymous1 = TASKDIALOGCONFIG_0 {
                hMainIcon: null_mut(),
            };
            config.pszMainInstruction = title.as_ptr();
            config.pszContent = text.as_ptr();
            if asks {
                config.cButtons = buttons.len() as u32;
                config.pButtons = buttons.as_ptr();
                config.nDefaultButton = GO;
            }
            if !question.checkbox.is_empty() {
                config.pszVerificationText = checkbox.as_ptr();
            }
            let (mut pressed, mut ticked) = (0, 0);
            if show(&config, &mut pressed, null_mut(), &mut ticked) == 0 {
                return (pressed == GO, ticked != 0);
            }
        }
        let how = if asks { MB_OKCANCEL } else { MB_OK } | MB_SETFOREGROUND | MB_TOPMOST;
        let whole = wide(&format!("{}\n\n{}", question.title, question.text));
        let answer = MessageBoxW(null_mut(), whole.as_ptr(), name.as_ptr(), how);
        (answer == IDOK || answer == IDYES, false)
    }
}

/// Asks for one file with one of these extensions, and calls `chosen` with it unless the user
/// cancels. Returns at once, as `show_alert` does.
pub fn choose_file(
    _mtm: MainThreadMarker,
    title: &str,
    extensions: &'static [&'static str],
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let title = title.to_owned();
    let ends: Vec<String> = extensions.iter().map(|end| format!("*.{end}")).collect();
    ask(
        move || run_files(&title, &[ends.join(";")], None),
        |path| {
            path.map(chosen);
        },
    );
}

/// As `choose_file`, for a program.
pub fn choose_program(_mtm: MainThreadMarker, title: &str, chosen: impl FnOnce(PathBuf) + 'static) {
    let title = title.to_owned();
    let ends = ["*.exe;*.cmd;*.bat;*.com".to_owned(), "*.*".to_owned()];
    ask(
        move || run_files(&title, &ends, None),
        |path| {
            path.map(chosen);
        },
    );
}

/// As `choose_file`, for a folder: `start` or what is there of it shows first. The dialog is
/// over the window `owner`, which waits for it.
pub fn choose_folder(
    _mtm: MainThreadMarker,
    owner: isize,
    title: &str,
    start: &Path,
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let (title, start) = (title.to_owned(), start.to_owned());
    ask(
        move || super::shell::pick_folder(owner, &title, &start),
        |path| {
            path.map(chosen);
        },
    );
}

/// As `choose_file`, for where to write one, with this name to begin with. The dialog itself
/// asks before replacing a file.
pub fn choose_where_to_save(
    _mtm: MainThreadMarker,
    title: &str,
    name: &str,
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let (title, name) = (title.to_owned(), name.to_owned());
    let end = Path::new(&name).extension().map_or_else(
        || "*.*".to_owned(),
        |end| format!("*.{}", end.to_string_lossy()),
    );
    ask(
        move || run_files(&title, &[end], Some(&name)),
        |path| {
            path.map(chosen);
        },
    );
}

/// `name` is for a file to write.
fn run_files(title: &str, ends: &[String], name: Option<&str>) -> Option<PathBuf> {
    // Each kind twice, what it shows and what it takes, and one more zero at the end.
    let mut kinds: Vec<u16> = ends
        .iter()
        .flat_map(|end| [wide(end), wide(end)])
        .flatten()
        .collect();
    kinds.push(0);
    let title = wide(title);
    let mut path = wide(name.unwrap_or_default());
    path.resize(32 * 1024, 0);
    let end = ends.first().and_then(|end| end.strip_prefix("*."));
    let end = wide(
        end.filter(|end| !end.contains(['*', ';']))
            .unwrap_or_default(),
    );
    // SAFETY: zeros are a valid value for each field left out; every buffer lives through the
    // call, with the length given.
    unsafe {
        let mut dialog: OPENFILENAMEW = std::mem::zeroed();
        dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        dialog.lpstrFilter = kinds.as_ptr();
        dialog.lpstrFile = path.as_mut_ptr();
        dialog.nMaxFile = path.len() as u32;
        dialog.lpstrTitle = title.as_ptr();
        dialog.lpstrDefExt = end.as_ptr();
        dialog.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_PATHMUSTEXIST;
        let done = if name.is_some() {
            dialog.Flags |= OFN_OVERWRITEPROMPT;
            GetSaveFileNameW(&mut dialog)
        } else {
            dialog.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut dialog)
        };
        if done == 0 {
            return None;
        }
    }
    let length = path.iter().position(|c| *c == 0)?;
    let path = String::from_utf16(&path[..length]).ok()?;
    Some(PathBuf::from(path))
}

/// Moves a file or folder to the Recycle Bin, where the user can get it back.
pub fn move_to_trash(path: &Path) -> io::Result<()> {
    // Only what is there and named in full: the call below would take `*` as every file.
    std::fs::symlink_metadata(path)?;
    let path = std::path::absolute(path)?;
    let text = path.to_str().ok_or(io::ErrorKind::InvalidFilename)?;
    if text.contains(['*', '?', '\0']) {
        return Err(io::ErrorKind::InvalidFilename.into());
    }
    // A list, which ends with one more zero.
    let mut from = wide(text);
    from.push(0);
    // SAFETY: the list lives through the call, and zeros are valid for the rest.
    unsafe {
        let mut what: SHFILEOPSTRUCTW = std::mem::zeroed();
        what.wFunc = FO_DELETE;
        what.pFrom = from.as_ptr();
        what.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16;
        let status = SHFileOperationW(&mut what);
        if status != 0 || what.fAnyOperationsAborted != 0 {
            return Err(io::Error::other(format!(
                "Windows did not move it: {status}"
            )));
        }
    }
    Ok(())
}
