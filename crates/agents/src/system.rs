//! What each system says about files and processes, where the standard library does not.

use std::fs::{File, Metadata};
use std::io;
use std::path::Path;
use std::process::Command;

/// Tells a file from one that took its place.
pub(crate) type Identity = (u64, u64);

#[cfg(unix)]
mod own {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    pub(crate) fn identity(_: &File, info: &Metadata) -> io::Result<Identity> {
        Ok((info.dev(), info.ino()))
    }

    /// How many names the file has.
    pub(crate) fn links(_: &Path, info: &Metadata) -> io::Result<u64> {
        Ok(info.nlink())
    }

    pub(crate) fn is_alive(pid: i32) -> bool {
        // SAFETY: signal 0 only asks whether the process exists.
        let found = unsafe { libc::kill(pid, 0) } == 0;
        // It may be another user's.
        found || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    /// Whether the system lets this file be started.
    pub(crate) fn is_launchable(_: &Path, info: &Metadata) -> bool {
        info.permissions().mode() & 0o111 != 0
    }

    /// Only Windows opens a console for a program.
    pub fn without_window(_: &mut Command) {}
}

#[cfg(windows)]
mod own {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, GetLastError, STILL_ACTIVE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle, GetShortPathNameW,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NO_WINDOW, GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    fn about(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
        // SAFETY: zeros are a valid value, and the handle is open while `file` lives.
        unsafe {
            let mut about: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
            match GetFileInformationByHandle(file.as_raw_handle(), &mut about) {
                0 => Err(io::Error::last_os_error()),
                _ => Ok(about),
            }
        }
    }

    pub(crate) fn identity(file: &File, _: &Metadata) -> io::Result<Identity> {
        let about = about(file)?;
        let index = u64::from(about.nFileIndexHigh) << 32 | u64::from(about.nFileIndexLow);
        Ok((about.dwVolumeSerialNumber.into(), index))
    }

    pub(crate) fn links(path: &Path, _: &Metadata) -> io::Result<u64> {
        Ok(about(&File::open(path)?)?.nNumberOfLinks.into())
    }

    pub(crate) fn is_alive(pid: i32) -> bool {
        let Ok(pid) = u32::try_from(pid) else {
            return false;
        };
        // SAFETY: the handle is checked before it is used, and closed once.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                // It may be another user's.
                return GetLastError() == ERROR_ACCESS_DENIED;
            }
            let mut code = 0;
            let asked = GetExitCodeProcess(process, &mut code);
            CloseHandle(process);
            // Any doubt is "alive".
            asked == 0 || code == STILL_ACTIVE as u32
        }
    }

    pub(crate) fn is_launchable(path: &Path, _: &Metadata) -> bool {
        let kind = path.extension().and_then(|kind| kind.to_str());
        kind.is_some_and(|kind| {
            ["exe", "cmd", "bat", "com"].contains(&kind.to_lowercase().as_str())
        })
    }

    /// The app has no console, so each program would open one.
    pub fn without_window(command: &mut Command) {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    /// The path by its old short names, which have no spaces. A disk may not keep them.
    pub(crate) fn short_path(path: &Path) -> Option<String> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut short = vec![0; 1024];
        // SAFETY: `wide` ends in zero, and the size given is that of `short`.
        let length =
            unsafe { GetShortPathNameW(wide.as_ptr(), short.as_mut_ptr(), short.len() as u32) };
        let length = usize::try_from(length).ok().filter(|n| *n > 0)?;
        String::from_utf16(short.get(..length)?).ok()
    }
}

pub use own::without_window;
pub(crate) use own::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_who_is_alive() {
        assert!(is_alive(std::process::id() as i32));
        assert!(!is_alive(2_147_483_646));
    }

    #[test]
    fn tells_a_file_from_the_one_in_its_place() {
        let folder = std::env::temp_dir().join(format!("clawd-identity-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let [one, two] = ["one", "two"].map(|name| folder.join(name));
        std::fs::write(&one, "1").unwrap();
        std::fs::write(&two, "2").unwrap();
        let of = |path: &Path| {
            let file = File::open(path).unwrap();
            identity(&file, &file.metadata().unwrap()).unwrap()
        };
        assert_eq!(of(&one), of(&one));
        assert_ne!(of(&one), of(&two));
        let links = |path: &Path| links(path, &std::fs::metadata(path).unwrap()).unwrap();
        assert_eq!(links(&one), 1);
        std::fs::hard_link(&one, folder.join("again")).unwrap();
        assert_eq!(links(&one), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
