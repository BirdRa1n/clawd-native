//! The user's own part of the registry.

use super::window::wide;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_DWORD, REG_SZ, RRF_RT_REG_BINARY,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW,
    RegSetKeyValueW,
};

pub(super) fn read_number(key: &str, name: &str) -> Option<u32> {
    let mut value = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the strings live through the call, and the result has room for this size.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(value)
}

fn read(root: HKEY, key: &str, name: &str, kind: u32) -> Option<Vec<u8>> {
    let (key, name) = (wide(key), wide(name));
    let mut size = 0;
    let get = |out: *mut u8, size: &mut u32| {
        // SAFETY: the strings live through the call, and `out` is null or has `size` bytes.
        unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                name.as_ptr(),
                kind,
                null_mut(),
                out.cast(),
                size,
            )
        }
    };
    if get(null_mut(), &mut size) != 0 {
        return None;
    }
    let mut bytes = vec![0; size as usize];
    let read = get(bytes.as_mut_ptr(), &mut size) == 0;
    bytes.truncate(size as usize);
    read.then_some(bytes)
}

pub(super) fn read_bytes(key: &str, name: &str) -> Option<Vec<u8>> {
    read(HKEY_CURRENT_USER, key, name, RRF_RT_REG_BINARY)
}

/// An empty name is the key's own value.
pub(super) fn read_text(key: &str, name: &str) -> Option<String> {
    text(HKEY_CURRENT_USER, key, name)
}

/// From the part about the computer, which is only read.
pub(crate) fn machine_text(key: &str, name: &str) -> Option<String> {
    text(HKEY_LOCAL_MACHINE, key, name)
}

fn text(root: HKEY, key: &str, name: &str) -> Option<String> {
    let bytes = read(root, key, name, RRF_RT_REG_SZ)?;
    let wide: Vec<u16> = (bytes.as_chunks::<2>().0.iter())
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|c| *c != 0)
        .collect();
    Some(String::from_utf16_lossy(&wide))
}

/// Whether it was written.
pub(super) fn write_text(key: &str, name: &str, value: &str) -> bool {
    let value = wide(value);
    // SAFETY: the strings live through the call, with the size of the value in bytes.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            size_of_val(value.as_slice()) as u32,
        ) == 0
    }
}

/// Whether it was written.
pub(super) fn write_number(key: &str, name: &str, value: u32) -> bool {
    // SAFETY: the strings and the number live through the call, with the number's size.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_DWORD,
            (&raw const value).cast(),
            size_of::<u32>() as u32,
        ) == 0
    }
}

/// With everything in it.
pub(super) fn delete_key(key: &str) {
    // SAFETY: the string lives through the call. One that is not there only says so.
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr()) };
}

pub(super) fn delete_value(key: &str, name: &str) {
    // SAFETY: the strings live through the call. One that is not there only says so.
    unsafe {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr());
    }
}
