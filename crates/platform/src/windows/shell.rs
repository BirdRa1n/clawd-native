//! What the Explorer's own objects do: shortcuts, the chooser of folders and the account's places.

use super::window::wide;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, S_FALSE, S_OK};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, SHCreateItemFromParsingName,
    SHGetKnownFolderPath, SIGDN_FILESYSPATH, ShellLink,
};
use windows_sys::core::{GUID, HRESULT, PCWSTR, PWSTR};

const SHELL_LINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const PERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
const OPEN_DIALOG: GUID = GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);
const SHELL_ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);

/// An object of the system, let go of when dropped. Its functions are known by their place in
/// its table, which never changes for an interface.
struct Object(*mut c_void);

impl Object {
    fn new(class: &GUID, interface: &GUID) -> Result<Self, String> {
        let mut made = null_mut();
        // SAFETY: both names live through the call, and the result has its place.
        let status = unsafe {
            CoCreateInstance(
                class,
                null_mut(),
                CLSCTX_INPROC_SERVER,
                interface,
                &mut made,
            )
        };
        good(status).map(|()| Self(made))
    }

    /// # Safety
    /// `F` is the type of the function at this place, with the object as its first argument.
    unsafe fn function<F: Copy>(&self, place: usize) -> F {
        // SAFETY: an object starts with the address of its table.
        unsafe {
            let table = *self.0.cast::<*const *const c_void>();
            std::mem::transmute_copy(&*table.add(place))
        }
    }

    fn as_other(&self, interface: &GUID) -> Result<Self, String> {
        type Query =
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
        let mut made = null_mut();
        // SAFETY: the first function of every object, with a place for the result.
        let status = unsafe { self.function::<Query>(0)(self.0, interface, &mut made) };
        good(status).map(|()| Self(made))
    }

    /// Calls a function that takes one text.
    ///
    /// # Safety
    /// The function at this place does.
    unsafe fn give(&self, place: usize, text: &str) -> Result<(), String> {
        type Give = unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT;
        // SAFETY: as promised, and the text lives through the call.
        good(unsafe { self.function::<Give>(place)(self.0, wide(text).as_ptr()) })
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        type Release = unsafe extern "system" fn(*mut c_void) -> u32;
        // SAFETY: the third function of every object; ours to let go of once.
        unsafe { self.function::<Release>(2)(self.0) };
    }
}

fn good(status: HRESULT) -> Result<(), String> {
    if status >= 0 {
        return Ok(());
    }
    // What the system says of its own errors.
    Err(std::io::Error::from_raw_os_error(status).to_string())
}

/// Runs `work` where this thread may use such objects.
fn with_objects<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: undone below when it was done here. A thread set up otherwise stays as it is.
    let status = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
    let result = work();
    if status == S_OK || status == S_FALSE {
        // SAFETY: as above.
        unsafe { CoUninitialize() };
    }
    result
}

/// One of the account's own places, wherever the owner moved it.
pub(super) fn known_folder(id: &GUID) -> Option<PathBuf> {
    let mut text: PWSTR = null_mut();
    // SAFETY: the text the system gives is given back, also after a failure.
    unsafe {
        let status = SHGetKnownFolderPath(id, 0, null_mut(), &mut text);
        let path = (status == S_OK && !text.is_null()).then(|| taken(text));
        CoTaskMemFree(text.cast());
        path.map(PathBuf::from)
    }
}

/// # Safety
/// `text` ends in a zero.
unsafe fn taken(text: PWSTR) -> String {
    // SAFETY: as promised.
    unsafe {
        let length = (0..).take_while(|at| *text.add(*at) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
    }
}

/// Writes a shortcut to `program`, in place of one that is there.
pub(super) fn write_shortcut(shortcut: &Path, program: &Path, about: &str) -> Result<(), String> {
    let folder = program.parent().unwrap_or(program);
    with_objects(|| {
        let link = Object::new(&ShellLink, &SHELL_LINK)?;
        // SAFETY: `IShellLinkW`: its words, folder and program are given at these places.
        unsafe {
            link.give(7, about)?;
            link.give(9, &folder.to_string_lossy())?;
            link.give(20, &program.to_string_lossy())?;
        }
        type Save = unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT;
        let file = link.as_other(&PERSIST_FILE)?;
        let path = wide(&shortcut.to_string_lossy());
        // SAFETY: `IPersistFile::Save`; the path lives through the call.
        good(unsafe { file.function::<Save>(6)(file.0, path.as_ptr(), 1) })
    })
}

/// The program a shortcut opens.
pub(super) fn shortcut_target(shortcut: &Path) -> Option<PathBuf> {
    if !shortcut.is_file() {
        return None;
    }
    with_objects(|| {
        let link = Object::new(&ShellLink, &SHELL_LINK).ok()?;
        let file = link.as_other(&PERSIST_FILE).ok()?;
        type Load = unsafe extern "system" fn(*mut c_void, PCWSTR, u32) -> HRESULT;
        type Path = unsafe extern "system" fn(*mut c_void, PWSTR, i32, *mut c_void, u32) -> HRESULT;
        let path = wide(&shortcut.to_string_lossy());
        let mut target = vec![0_u16; 1024];
        // SAFETY: `IPersistFile::Load` and `IShellLinkW::GetPath`, with a buffer of the length
        // given and without the details of the file.
        unsafe {
            good(file.function::<Load>(5)(file.0, path.as_ptr(), 0)).ok()?;
            let length = target.len() as i32 - 1;
            let get = link.function::<Path>(3);
            good(get(link.0, target.as_mut_ptr(), length, null_mut(), 0)).ok()?;
            let target = taken(target.as_mut_ptr());
            (!target.is_empty()).then(|| PathBuf::from(target))
        }
    })
}

/// Asks for a folder, over the window `owner`. `None` when the owner of the computer cancels.
pub(super) fn pick_folder(owner: isize, title: &str, start: &Path) -> Option<PathBuf> {
    with_objects(|| {
        let dialog = Object::new(&FileOpenDialog, &OPEN_DIALOG).ok()?;
        type Set = unsafe extern "system" fn(*mut c_void, u32) -> HRESULT;
        type Get = unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT;
        type Show = unsafe extern "system" fn(*mut c_void, HWND) -> HRESULT;
        type With = unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT;
        type Result = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
        type Name = unsafe extern "system" fn(*mut c_void, i32, *mut PWSTR) -> HRESULT;
        // The nearest one that is there.
        let start = start.ancestors().find(|it| it.is_dir());
        // SAFETY: `IFileOpenDialog` and `IShellItem`, by the places of their functions; each
        // result has its place, and the text is given back.
        unsafe {
            let mut options = 0;
            good(dialog.function::<Get>(10)(dialog.0, &mut options)).ok()?;
            let options = options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM;
            good(dialog.function::<Set>(9)(dialog.0, options)).ok()?;
            let _ = dialog.give(17, title);
            if let Some(start) = start {
                let path = wide(&start.to_string_lossy());
                let mut item = null_mut();
                let made =
                    SHCreateItemFromParsingName(path.as_ptr(), null_mut(), &SHELL_ITEM, &mut item);
                if made == S_OK {
                    let item = Object(item);
                    dialog.function::<With>(12)(dialog.0, item.0);
                }
            }
            good(dialog.function::<Show>(3)(dialog.0, owner as HWND)).ok()?;
            let mut item = null_mut();
            good(dialog.function::<Result>(20)(dialog.0, &mut item)).ok()?;
            let item = Object(item);
            let mut text: PWSTR = null_mut();
            good(item.function::<Name>(5)(
                item.0,
                SIGDN_FILESYSPATH,
                &mut text,
            ))
            .ok()?;
            let path = taken(text);
            CoTaskMemFree(text.cast());
            Some(PathBuf::from(path))
        }
    })
}
