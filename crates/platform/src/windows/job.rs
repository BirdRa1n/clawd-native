//! A program that ends with everything it started.

use std::io;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtResumeProcess(process: HANDLE) -> i32;
}

#[derive(Debug)]
pub(crate) struct Job(HANDLE);

// SAFETY: a handle of the system, which any thread may use.
unsafe impl Send for Job {}

impl Job {
    pub fn start(command: &mut Command) -> io::Result<(Child, Self)> {
        // SAFETY: a job without a name; the result is checked.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = Self(job);
        // Still until it is in the job, so that nothing it starts can escape.
        command.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        let mut child = command.spawn()?;
        let process: HANDLE = child.as_raw_handle();
        // SAFETY: both handles are open.
        let ready = unsafe {
            AssignProcessToJobObject(job.0, process) != 0 && NtResumeProcess(process) >= 0
        };
        if !ready {
            let problem = io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(problem);
        }
        Ok((child, job))
    }

    pub fn kill(&self) {
        // SAFETY: our own job.
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: made by `start` and closed once. What still runs goes on.
        unsafe { CloseHandle(self.0) };
    }
}
