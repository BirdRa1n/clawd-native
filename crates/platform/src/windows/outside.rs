//! What the app asks of the system around it: the clock, folders, a terminal, notices, sounds.

use super::main_loop::own_hub;
use super::status_item::{room_for, shown_icon};
use super::window::wide;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::Media::Multimedia::mciSendStringW;
use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::{GetSystemDirectoryW, GetTickCount64};
use windows_sys::Win32::System::Threading::{CREATE_NEW_CONSOLE, CREATE_NO_WINDOW};
use windows_sys::Win32::System::Time::{
    FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIIF_RESPECT_QUIET_TIME, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{LoadIconW, SW_SHOWNORMAL};

/// From 1601, where the system's file times start, to 1970.
const TO_1970: i64 = 11_644_473_600_000;

/// How far the clock here is from UTC at that moment, with its own daylight rules.
pub fn offset_minutes(epoch_ms: i64) -> i32 {
    let ticks = (epoch_ms.saturating_add(TO_1970)).saturating_mul(10_000);
    let Ok(ticks) = u64::try_from(ticks) else {
        return 0;
    };
    let from = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    // SAFETY: zeros are valid values, and each call only writes the structure it is given.
    let local = unsafe {
        let (mut utc, mut here): (SYSTEMTIME, SYSTEMTIME) = std::mem::zeroed();
        let mut local: FILETIME = std::mem::zeroed();
        if FileTimeToSystemTime(&from, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &utc, &mut here) == 0
            || SystemTimeToFileTime(&here, &mut local) == 0
        {
            return 0;
        }
        u64::from(local.dwHighDateTime) << 32 | u64::from(local.dwLowDateTime)
    };
    let apart = local as f64 - ticks as f64;
    (apart / 600_000_000.0).round() as i32
}

/// When Windows last started, in milliseconds since 1970.
pub fn started_at() -> Option<f64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    // SAFETY: a plain question. The count goes on during sleep.
    let up = unsafe { GetTickCount64() };
    Some(now.as_millis() as f64 - up as f64)
}

/// Shows a folder in the File Explorer. Returns at once.
pub fn open_folder(folder: &Path) -> io::Result<()> {
    // A file would start.
    if !folder.is_dir() {
        return Err(io::Error::from(io::ErrorKind::NotADirectory));
    }
    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let verb = wide("explore");
    // SAFETY: both texts end in zero and live through the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // As the system counts: more than 32 is well.
    if result as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// `C:\Windows\System32`, from the system and not from the environment.
fn system_folder() -> PathBuf {
    let mut path = [0_u16; 260];
    // SAFETY: the size given is that of `path`.
    let length = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), path.len() as u32) };
    match path.get(..length as usize) {
        Some(path) if !path.is_empty() => PathBuf::from(String::from_utf16_lossy(path)),
        _ => PathBuf::from(r"C:\Windows\System32"),
    }
}

/// A program of the system's own, such as `curl.exe`, wherever `PATH` leads.
pub fn system_program(name: &str) -> PathBuf {
    system_folder().join(name)
}

/// The words as PowerShell reads them back whole. `None` when one cannot be passed on: Windows
/// PowerShell loses the double quotes in what it gives to a program.
fn powershell_line(words: &[String]) -> Option<String> {
    let odd =
        |word: &String| word.is_empty() || word.contains(|c: char| c == '"' || c.is_control());
    if words.is_empty() || words.iter().any(odd) {
        return None;
    }
    let quoted = words.iter().map(|word| {
        // It takes the curly ones for quotes, too.
        let doubled: String = (word.chars())
            .flat_map(|c| {
                let twice = matches!(c, '\'' | '\u{2018}'..='\u{201B}');
                std::iter::repeat_n(c, 1 + usize::from(twice))
            })
            .collect();
        format!("'{doubled}'")
    });
    Some(format!("& {}", quoted.collect::<Vec<_>>().join(" ")))
}

/// Opens a terminal, the one the owner chose in Windows, on a program with these arguments. It
/// stays open when the program ends. `variable` is set for it, or taken away.
pub fn open_terminal(
    words: &[String],
    folder: Option<&Path>,
    variable: Option<(&str, Option<&str>)>,
) -> bool {
    let Some(line) = powershell_line(words) else {
        return false;
    };
    let mut command = Command::new(system_program(r"WindowsPowerShell\v1.0\powershell.exe"));
    command.args(["-NoLogo", "-NoExit", "-Command", &line]);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    match variable {
        Some((name, Some(value))) => drop(command.env(name, value)),
        Some((name, None)) => drop(command.env_remove(name)),
        None => {}
    }
    command.creation_flags(CREATE_NEW_CONSOLE).spawn().is_ok()
}

/// A notice of the system, from the icon in the notification area. Without the icon, it is
/// there only for the notice.
pub fn show_notification(title: &str, body: &str) -> bool {
    let fill = |data: &mut NOTIFYICONDATAW| {
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_RESPECT_QUIET_TIME;
        room_for(&mut data.szInfoTitle, title);
        room_for(&mut data.szInfo, body);
    };
    // SAFETY: zeros are a valid value for each field left out.
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    fill(&mut data);
    if let Some((window, id)) = shown_icon() {
        (data.hWnd, data.uID) = (window, id);
        // SAFETY: a structure with its size, about our own icon.
        return unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) != 0 };
    }
    let Some(window) = own_hub() else {
        return false;
    };
    const FOR_NOTICE: u32 = 2;
    (data.hWnd, data.uID) = (window, FOR_NOTICE);
    data.uFlags |= NIF_ICON;
    // SAFETY: the program's own icon, which is not to be freed, and a structure with its size.
    let shown = unsafe {
        data.hIcon = LoadIconW(
            GetModuleHandleW(std::ptr::null()),
            std::ptr::without_provenance(1),
        );
        Shell_NotifyIconW(NIM_ADD, &data) != 0
    };
    if shown {
        std::thread::sleep(Duration::from_secs(12));
        // SAFETY: as above.
        unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
    }
    shown
}

/// How the program is told to be the player of one sound.
pub const PLAYER: &str = "play-sound";

/// Plays a file to its end or for this long, at a volume from 0 to 1. In its own process: a
/// broken file cannot harm the pet, and its memory goes away.
pub fn play_sound(file: &Path, volume: f64, longest: Duration) -> io::Result<()> {
    Command::new(std::env::current_exe()?)
        .arg(PLAYER)
        .arg(file)
        .arg(volume.clamp(0.0, 1.0).to_string())
        .arg(longest.as_secs().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(drop)
}

/// The other end of [`play_sound`]: what follows [`PLAYER`] among the arguments.
pub fn be_player(arguments: &[OsString]) -> Result<(), String> {
    let [file, volume, longest] = arguments else {
        return Err("usage: play-sound <file> <volume> <seconds>".into());
    };
    let number = |text: &OsStr| text.to_str().and_then(|text| text.parse::<f64>().ok());
    let volume = number(volume).unwrap_or(1.0).clamp(0.0, 1.0);
    let longest = number(longest).unwrap_or(10.0).clamp(0.0, 60.0);
    let file = short(Path::new(file)).ok_or("the file has a name that cannot be played")?;
    say(&format!("open \"{file}\" type mpegvideo alias sound"))?;
    // Some sounds have no volume of their own.
    let _ = say(&format!(
        "setaudio sound volume to {}",
        (volume * 1000.0).round()
    ));
    say("play sound")?;
    let end = Instant::now() + Duration::from_secs_f64(longest);
    while Instant::now() < end && say("status sound mode")? == "playing" {
        std::thread::sleep(Duration::from_millis(50));
    }
    say("close sound").map(drop)
}

/// The player refuses long names; the disk may have a short one.
fn short(file: &Path) -> Option<String> {
    let text = file.to_str().filter(|text| !text.contains('"'))?;
    let text = text.strip_prefix(r"\\?\").unwrap_or(text);
    if text.len() < 120 {
        return Some(text.into());
    }
    let mut path = [0_u16; 1024];
    // SAFETY: the name ends in zero, and the size given is that of `path`.
    let length =
        unsafe { GetShortPathNameW(wide(text).as_ptr(), path.as_mut_ptr(), path.len() as u32) };
    let found = path.get(..length as usize).filter(|it| !it.is_empty());
    Some(found.map_or_else(|| text.into(), String::from_utf16_lossy))
}

/// One command to the system's player, and its answer.
fn say(what: &str) -> Result<String, String> {
    let mut answer = [0_u16; 128];
    // SAFETY: the command ends in zero, and the size given is that of `answer`.
    let problem = unsafe {
        mciSendStringW(
            wide(what).as_ptr(),
            answer.as_mut_ptr(),
            answer.len() as u32,
            std::ptr::null_mut(),
        )
    };
    if problem != 0 {
        return Err(format!("the player said {problem}"));
    }
    let end = answer.iter().position(|c| *c == 0).unwrap_or(answer.len());
    Ok(String::from_utf16_lossy(&answer[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_reach_powershell_whole() {
        let line = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            powershell_line(&words)
        };
        assert_eq!(
            line(&[r"C:\a b\ssh.exe", "-i", "it's $home", "me@box"]).unwrap(),
            r"& 'C:\a b\ssh.exe' '-i' 'it''s $home' 'me@box'"
        );
        assert_eq!(line(&["a\u{2019}b"]).unwrap(), "& 'a\u{2019}\u{2019}b'");
        assert_eq!(line(&["a", "say \"hi\""]), None);
        assert_eq!(line(&["a", "b\nc"]), None);
        assert_eq!(line(&[]), None);
    }

    #[test]
    fn what_powershell_reads_is_what_was_said() {
        let said = "it's $env:PATH; `x \u{2018}y\u{2019} & (1)";
        let line = powershell_line(&["Write-Output".into(), said.into()]).unwrap();
        // As it is given, without the console's own letters in between.
        let line = format!("[Console]::OutputEncoding = [Text.Encoding]::UTF8; {line}");
        let output = Command::new(system_program(r"WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-Command", &line])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), said);
    }

    #[test]
    fn the_clock_and_the_start_of_windows_make_sense() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let offset = offset_minutes(now.as_millis() as i64);
        assert!((-12 * 60..=14 * 60).contains(&offset), "{offset}");
        assert_eq!(offset % 15, 0);
        let started = started_at().unwrap();
        assert!(started < now.as_millis() as f64 && started > 0.0);
    }

    #[test]
    fn a_file_is_not_opened_as_a_folder() {
        assert!(open_folder(&system_program("curl.exe")).is_err());
    }

    #[test]
    fn a_broken_sound_is_an_error() {
        let file = std::env::temp_dir().join(format!("clawd-broken-{}.mp3", std::process::id()));
        std::fs::write(&file, "not a sound").unwrap();
        let played = be_player(&[file.clone().into(), "0".into(), "1".into()]);
        std::fs::remove_file(&file).unwrap();
        assert!(played.is_err());
        assert!(be_player(&["C:\\nothing.wav".into(), "0".into(), "1".into()]).is_err());
    }
}
