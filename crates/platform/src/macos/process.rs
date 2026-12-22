use crate::Process;
use block2::RcBlock;
use dispatch2::{DispatchObject, DispatchQueue, DispatchRetained, DispatchSource};
use objc2::MainThreadMarker;
use std::ffi::{CStr, c_void};
use std::mem::{MaybeUninit, size_of};
use std::ptr::null_mut;

/// `None` if it is gone. Another user's process only shows its name.
pub fn read_process(pid: u32) -> Option<Process> {
    let pid = i32::try_from(pid).ok()?;
    let mut info = MaybeUninit::<libc::proc_bsdshortinfo>::uninit();
    let size = size_of::<libc::proc_bsdshortinfo>() as i32;
    // SAFETY: the buffer has the size we give. The call fills all of it or returns less.
    let info = unsafe {
        let flavor = libc::PROC_PIDT_SHORTBSDINFO;
        if libc::proc_pidinfo(pid, flavor, 0, info.as_mut_ptr().cast(), size) != size {
            return None;
        }
        info.assume_init()
    };
    let args = read_args(pid).filter(|args| !args.is_empty());
    Some(Process {
        parent: info.pbsi_ppid,
        args: args.unwrap_or_else(|| {
            let name: Vec<u8> = info.pbsi_comm.iter().map(|byte| *byte as u8).collect();
            let name = CStr::from_bytes_until_nul(&name).unwrap_or_default();
            vec![name.to_string_lossy().into_owned()]
        }),
    })
}

/// The kernel gives the number of arguments, the file, padding zeros, and then the arguments.
fn read_args(pid: i32) -> Option<Vec<String>> {
    let mut query = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size = 0;
    let mut read = |buffer: *mut c_void, size: &mut usize| {
        // SAFETY: the query has three numbers, and the buffer is null or has `size` bytes.
        unsafe { libc::sysctl(query.as_mut_ptr(), 3, buffer, size, null_mut(), 0) == 0 }
    };
    if !read(null_mut(), &mut size) {
        return None;
    }
    let mut buffer = vec![0_u8; size];
    if !read(buffer.as_mut_ptr().cast(), &mut size) {
        return None;
    }
    buffer.truncate(size);
    let (count, rest) = buffer.split_first_chunk::<4>()?;
    let count = usize::try_from(i32::from_ne_bytes(*count)).ok()?;
    let file_end = rest.iter().position(|byte| *byte == 0)?;
    let start = rest[file_end..].iter().position(|byte| *byte != 0)?;
    let args = rest[file_end + start..]
        .split(|byte| *byte == 0)
        .take(count);
    Some(
        args.map(|arg| String::from_utf8_lossy(arg).into_owned())
            .collect(),
    )
}

/// Reports the end of a process once, even if it is already gone. Without polling.
pub struct ExitMonitor(DispatchRetained<DispatchSource>);

impl ExitMonitor {
    /// `on_exit` runs on the main thread, never inside this call and not after a drop.
    pub fn new(_mtm: MainThreadMarker, pid: u32, on_exit: impl Fn() + 'static) -> Self {
        unsafe extern "C" {
            static _dispatch_source_type_proc: c_void;
        }
        const EXIT: usize = libc::NOTE_EXIT as usize;
        let block = RcBlock::new(on_exit);
        // SAFETY: the type is a constant of libdispatch that takes a process and these flags.
        // The main queue runs and frees the block on the main thread, where it was made.
        unsafe {
            let kind = (&raw const _dispatch_source_type_proc).cast_mut().cast();
            let source = DispatchSource::new(kind, pid as usize, EXIT, Some(DispatchQueue::main()));
            source.set_event_handler_with_block(RcBlock::as_ptr(&block));
            source.activate();
            Self(source)
        }
    }
}

impl Drop for ExitMonitor {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// What the system says under this name, as its bytes.
pub(crate) fn system_value(name: &str) -> Option<Vec<u8>> {
    let name = std::ffi::CString::new(name).ok()?;
    let read = |buffer: *mut libc::c_void, size: &mut usize| {
        // SAFETY: the name lives through the call, and `buffer` is null or has `size` bytes.
        unsafe { libc::sysctlbyname(name.as_ptr(), buffer, size, null_mut(), 0) == 0 }
    };
    let mut size = 0;
    if !read(null_mut(), &mut size) {
        return None;
    }
    let mut bytes = vec![0_u8; size];
    let read = read(bytes.as_mut_ptr().cast(), &mut size);
    bytes.truncate(size);
    read.then_some(bytes)
}
