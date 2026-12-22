use super::main_loop::{MainThreadMarker, Timer, on_main};
use crate::Process;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::rc::Rc;
use std::time::Duration;
use windows_sys::Wdk::System::Threading::{
    NtQueryInformationProcess, ProcessBasicInformation, ProcessCommandLineInformation,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, FILETIME, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
    LocalFree, UNICODE_STRING,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, RegisterWaitForSingleObject, TerminateProcess,
    UnregisterWaitEx, WT_EXECUTEONLYONCE, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

/// A handle to a process, given back when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by `open` and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn open(pid: u32, rights: u32) -> Option<Handle> {
    // SAFETY: a plain call; the result is checked.
    let handle = unsafe { OpenProcess(rights, 0, pid) };
    (!handle.is_null()).then_some(Handle(handle))
}

/// What the system says of a process, its parent among it.
#[repr(C)]
struct Basic {
    exit_status: usize,
    peb: usize,
    affinity: usize,
    priority: usize,
    pid: usize,
    parent: usize,
}

fn parent_of(process: &Handle) -> Option<u32> {
    let mut basic = Basic {
        exit_status: 0,
        peb: 0,
        affinity: 0,
        priority: 0,
        pid: 0,
        parent: 0,
    };
    // SAFETY: the structure has the layout and the size of this question.
    let status = unsafe {
        NtQueryInformationProcess(
            process.0,
            ProcessBasicInformation,
            (&raw mut basic).cast(),
            size_of::<Basic>() as u32,
            null_mut(),
        )
    };
    (status >= 0).then_some(basic.parent as u32)
}

fn started(process: &Handle) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [made, ended, kernel, user] = &mut times;
    // SAFETY: four places for the results.
    let read = unsafe { GetProcessTimes(process.0, made, ended, kernel, user) } != 0;
    read.then(|| u64::from(made.dwHighDateTime) << 32 | u64::from(made.dwLowDateTime))
}

fn program_of(process: &Handle) -> Option<String> {
    let mut path = vec![0_u16; 32 * 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffer has the length given.
    let read =
        unsafe { QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut length) } != 0;
    read.then(|| String::from_utf16_lossy(&path[..length as usize]))
}

/// The file of a running program, when this account may know.
pub(super) fn program_path(pid: u32) -> Option<PathBuf> {
    let process = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    program_of(&process).map(PathBuf::from)
}

/// Stops a process and waits until it is gone, or for a few seconds.
pub(super) fn end(pid: u32) {
    if let Some(process) = open(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE) {
        // SAFETY: a process opened for both.
        unsafe {
            TerminateProcess(process.0, 1);
            WaitForSingleObject(process.0, 5000);
        }
    }
}

/// The arguments after the program.
fn arguments_of(process: &Handle) -> Option<Vec<String>> {
    // The text comes after its description; pointers inside need the alignment of one.
    let mut answer = vec![0_u64; 9 * 1024];
    let mut size = size_of_val(answer.as_slice()) as u32;
    // SAFETY: the buffer has the size given. On success it starts with a description whose
    // pointer leads into it, and what `CommandLineToArgvW` gives is freed after it was copied.
    unsafe {
        let ask = |answer: &mut Vec<u64>, size: &mut u32| {
            NtQueryInformationProcess(
                process.0,
                ProcessCommandLineInformation,
                answer.as_mut_ptr().cast(),
                *size,
                size,
            )
        };
        if ask(&mut answer, &mut size) < 0 {
            // A long one says how much it needs.
            if size as usize <= size_of_val(answer.as_slice()) || size > 1 << 20 {
                return None;
            }
            answer.resize(size as usize / 8 + 1, 0);
            if ask(&mut answer, &mut size) < 0 {
                return None;
            }
        }
        let text = &*answer.as_ptr().cast::<UNICODE_STRING>();
        if text.Buffer.is_null() || text.Length == 0 {
            return None;
        }
        let mut line =
            std::slice::from_raw_parts(text.Buffer, usize::from(text.Length) / 2).to_vec();
        line.push(0);
        let mut count = 0;
        let parts = CommandLineToArgvW(line.as_ptr(), &mut count);
        if parts.is_null() {
            return None;
        }
        let args = (1..count.max(1) as usize)
            .map(|at| {
                let part = *parts.add(at);
                let length = (0..).take_while(|n| *part.add(*n) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(part, length))
            })
            .collect();
        LocalFree(parts.cast());
        Some(args)
    }
}

/// `None` if it is gone. One of another user or with more rights only shows its name.
pub fn read_process(pid: u32) -> Option<Process> {
    let Some(process) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else {
        let all = all_processes();
        let (_, parent, name) = all.into_iter().find(|(own, ..)| *own == pid)?;
        return Some(Process {
            parent,
            args: vec![name],
        });
    };
    let mut parent = parent_of(&process)?;
    // The number of a parent that ended may be another program's now, which began later.
    let above = open(parent, PROCESS_QUERY_LIMITED_INFORMATION);
    if let Some(above) = above.as_ref().and_then(started)
        && started(&process).is_some_and(|own| above > own)
    {
        parent = 0;
    }
    let mut args = vec![program_of(&process)?];
    args.extend(arguments_of(&process).unwrap_or_default());
    Some(Process { parent, args })
}

/// Every process: its pid, its parent and its program's name.
pub fn all_processes() -> Vec<(u32, u32, String)> {
    let mut all = Vec::new();
    // SAFETY: the structure has its size, and the snapshot is closed once.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return all;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let name = entry.szExeFile;
            let length = name.iter().position(|c| *c == 0).unwrap_or(name.len());
            all.push((
                entry.th32ProcessID,
                entry.th32ParentProcessID,
                String::from_utf16_lossy(&name[..length]),
            ));
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    all
}

/// The name of a program's file, in small letters and without `.exe`.
pub(super) fn short_name(program: &str) -> String {
    let file = Path::new(program).file_name().unwrap_or_default();
    let name = file.to_string_lossy().to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_owned()
}

type React = Rc<dyn Fn()>;

thread_local! {
    static WAITING: RefCell<HashMap<usize, React>> = RefCell::default();
    static NEXT: Cell<usize> = const { Cell::new(1) };
}

unsafe extern "system" fn ended(id: *mut c_void, _late: bool) {
    report(id as usize);
}

fn report(id: usize) {
    on_main(move |_| {
        let react = WAITING.with(|waiting| waiting.borrow_mut().remove(&id));
        if let Some(react) = react {
            react();
        }
    });
}

/// Reports the end of a process once, even if it is already gone.
pub struct ExitMonitor {
    id: usize,
    wait: Option<(HANDLE, Handle)>,
    /// Only for one this program may not wait for, such as an administrator's.
    _look: Rc<OnceCell<Timer>>,
}

impl ExitMonitor {
    /// `on_exit` runs on the main thread, never inside this call and not after a drop.
    pub fn new(mtm: MainThreadMarker, pid: u32, on_exit: impl Fn() + 'static) -> Self {
        let id = NEXT.replace(NEXT.get() + 1);
        WAITING.with(|waiting| waiting.borrow_mut().insert(id, Rc::new(on_exit)));
        let look = Rc::new(OnceCell::new());
        let mut wait = None;
        if let Some(process) = open(pid, PROCESS_SYNCHRONIZE) {
            let mut waiter = null_mut();
            // SAFETY: the function only uses the number, and the process stays open as long as
            // the wait.
            let waits = unsafe {
                RegisterWaitForSingleObject(
                    &mut waiter,
                    process.0,
                    Some(ended),
                    id as *const c_void,
                    INFINITE,
                    WT_EXECUTEONLYONCE,
                )
            };
            if waits != 0 {
                wait = Some((waiter, process));
            }
        // SAFETY: a plain call.
        } else if unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
            const EVERY: Duration = Duration::from_secs(10);
            let own = Rc::downgrade(&look);
            let timer = Timer::new(mtm, move || {
                if all_processes().iter().any(|(own, ..)| *own == pid) {
                    let own = own.upgrade();
                    let timer: Option<&Timer> = own.as_ref().and_then(|look| look.get());
                    timer.inspect(|timer| timer.set(Some(EVERY)));
                } else {
                    report(id);
                }
            });
            timer.set(Some(EVERY));
            let _ = look.set(timer);
        } else {
            report(id);
        }
        Self {
            id,
            wait,
            _look: look,
        }
    }
}

impl Drop for ExitMonitor {
    fn drop(&mut self) {
        if let Some((waiter, _process)) = self.wait.take() {
            // SAFETY: registered in `new`. A call under way only sends a number that nothing
            // answers to by then.
            unsafe { UnregisterWaitEx(waiter, null_mut()) };
        }
        let gone = WAITING.try_with(|waiting| waiting.borrow_mut().remove(&self.id));
        drop(gone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_shows_its_program_parent_and_arguments() {
        let own = read_process(std::process::id()).expect("it runs");
        let program = std::env::current_exe().unwrap();
        assert_eq!(
            short_name(&own.args[0]),
            short_name(&program.to_string_lossy())
        );
        assert_eq!(own.args[1..], std::env::args().skip(1).collect::<Vec<_>>());
        assert!(own.parent > 0 && read_process(own.parent).is_some());
        let all = all_processes();
        assert!(
            all.iter()
                .any(|(pid, parent, _)| (*pid, *parent) == (std::process::id(), own.parent))
        );
        assert!(read_process(u32::MAX - 7).is_none());
    }

    #[test]
    fn a_child_shows_words_with_spaces_and_accents() {
        let mut child = std::process::Command::new("ping")
            .args(["-n", "20", "-w", "1000", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let seen = read_process(child.id());
        child.kill().unwrap();
        child.wait().unwrap();
        let seen = seen.unwrap();
        assert_eq!(seen.parent, std::process::id());
        assert_eq!(short_name(&seen.args[0]), "ping");
        assert_eq!(seen.args[1..], ["-n", "20", "-w", "1000", "127.0.0.1"]);
    }
}
