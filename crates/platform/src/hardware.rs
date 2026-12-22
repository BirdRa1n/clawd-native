//! The computer the app runs on, in the few words the Settings show. It only reads, and nothing
//! that names this one computer, such as its serial number.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Mac,
    Windows,
    Linux,
}

/// What could not be read is empty, or 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hardware {
    pub system: System,
    pub model: String,
    /// The system and its version.
    pub os: String,
    pub chip: String,
    pub cores: u32,
    /// Of those, the fast ones and the frugal ones, when there are two kinds.
    pub kinds: Option<[u32; 2]>,
    pub memory: u64,
}

impl Hardware {
    /// A few milliseconds.
    pub fn read() -> Self {
        read()
    }

    /// In whole gigabytes, as computers are sold.
    pub fn gigabytes(&self) -> u64 {
        (self.memory as f64 / (1_u64 << 30) as f64).round() as u64
    }
}

/// A picture of ours for each system, not its maker's logo. It reads on light and on dark.
pub fn icon(system: System) -> &'static str {
    match system {
        // A laptop.
        System::Mac => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><rect x="10" y="13" width="44" height="31" rx="4" fill="#c0602f"/><rect x="13" y="16" width="38" height="25" rx="1.5" fill="#ffd9b8"/><path d="M28 16h8v1.5a1.5 1.5 0 0 1-1.500 1.500h-5a1.500 1.500 0 0 1-1.500-1.500z" fill="#c0602f"/><path d="M13 37c8-6 15-5 21-2s12 2 17-1v5.500a1.500 1.500 0 0 1-1.500 1.500h-35a1.500 1.500 0 0 1-1.500-1.500z" fill="#e98a4b"/><circle cx="43" cy="24" r="3.500" fill="#f2a93b"/><path d="M4 46h56v1.500a4.500 4.500 0 0 1-4.500 4.500h-47a4.500 4.500 0 0 1-4.500-4.500z" fill="#e98a4b"/></svg>"##
        }
        // A display with four panes on it.
        System::Windows => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><rect x="6" y="9" width="52" height="37" rx="4" fill="#c0602f"/><rect x="9" y="12" width="46" height="31" rx="1.500" fill="#ffd9b8"/><path d="M22 17.500h9v9h-9zM33 17.500h9v9h-9zM22 28.500h9v9h-9zM33 28.500h9v9h-9z" fill="#e98a4b"/><path d="M27 46h10v5h-10z" fill="#c0602f"/><rect x="19" y="51" width="26" height="4" rx="2" fill="#e98a4b"/></svg>"##
        }
        // A penguin.
        System::Linux => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><path d="M32 6c-8 0-12 6-12 14 0 7-8 13-8 24 0 9 9 13 20 13s20-4 20-13c0-11-8-17-8-24 0-8-4-14-12-14z" fill="#8a4526"/><path d="M32 25c-7 0-12 9-12 18 0 7 5 11 12 11s12-4 12-11c0-9-5-18-12-18z" fill="#ffd9b8"/><circle cx="27.500" cy="17" r="3.500" fill="#fff"/><circle cx="36.500" cy="17" r="3.500" fill="#fff"/><circle cx="28.300" cy="17.500" r="1.600" fill="#3a1c10"/><circle cx="35.700" cy="17.500" r="1.600" fill="#3a1c10"/><path d="M27 22.500h10l-5 5.500z" fill="#f2a93b"/><ellipse cx="23" cy="57" rx="8" ry="3.500" fill="#f2a93b"/><ellipse cx="41" cy="57" rx="8" ry="3.500" fill="#f2a93b"/></svg>"##
        }
    }
}

#[cfg(target_os = "macos")]
fn read() -> Hardware {
    use crate::macos::system_value;
    let text = |name: &str| {
        let bytes = system_value(name).unwrap_or_default();
        let end = bytes.iter().position(|byte| *byte == 0);
        String::from_utf8_lossy(&bytes[..end.unwrap_or(bytes.len())]).into_owned()
    };
    let number = |name: &str| {
        let mut whole = [0; 8];
        let bytes = system_value(name).unwrap_or_default();
        let length = bytes.len().min(8);
        whole[..length].copy_from_slice(&bytes[..length]);
        u64::from_le_bytes(whole)
    };
    let kinds = ["hw.perflevel0.physicalcpu", "hw.perflevel1.physicalcpu"];
    let kinds = kinds.map(|name| number(name) as u32);
    let sold_as = std::process::Command::new("/usr/sbin/ioreg")
        .args(["-rd1", "-c", "IOPlatformDevice", "-k", "product-name"])
        .output();
    let sold_as =
        sold_as.map(|output| product_name(&String::from_utf8_lossy(&output.stdout)).to_owned());
    Hardware {
        system: System::Mac,
        model: (sold_as.ok().filter(|name| !name.is_empty())).unwrap_or_else(|| text("hw.model")),
        os: format!("macOS {}", text("kern.osproductversion")),
        chip: text("machdep.cpu.brand_string"),
        cores: number("hw.physicalcpu") as u32,
        kinds: kinds.iter().all(|kind| *kind > 0).then_some(kinds),
        memory: number("hw.memsize"),
    }
}

/// From the lines of `ioreg`; empty on an Intel Mac, which has no such name.
#[cfg(any(test, target_os = "macos"))]
fn product_name(lines: &str) -> &str {
    (lines.lines())
        .find_map(|line| line.split_once("\"product-name\" = <\""))
        .and_then(|(_, rest)| rest.split_once("\">"))
        .map_or("", |(name, _)| name)
}

#[cfg(windows)]
fn read() -> Hardware {
    use crate::windows::{machine_text, total_memory};
    const SYSTEM: &str = r"HARDWARE\DESCRIPTION\System\BIOS";
    const CHIP: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let text = |key, name| {
        let text = machine_text(key, name).unwrap_or_default();
        text.trim().to_owned()
    };
    let build = text(VERSION, "CurrentBuild");
    // Windows 11 still calls itself 10 there.
    let name = if build.parse::<u32>().is_ok_and(|build| build >= 22000) {
        "Windows 11"
    } else {
        "Windows 10"
    };
    let release = text(VERSION, "DisplayVersion");
    let maker = text(SYSTEM, "SystemManufacturer");
    let model = text(SYSTEM, "SystemProductName");
    Hardware {
        system: System::Windows,
        model: format!("{maker} {model}").trim().to_owned(),
        os: format!("{name} {release} ({build})"),
        chip: text(CHIP, "ProcessorNameString"),
        cores: std::thread::available_parallelism().map_or(0, |cores| cores.get() as u32),
        kinds: None,
        memory: total_memory(),
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn read() -> Hardware {
    let file = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
    linux(
        &file("/sys/devices/virtual/dmi/id/product_name"),
        &file("/etc/os-release"),
        &file("/proc/cpuinfo"),
        &file("/proc/meminfo"),
    )
}

/// From the files where Linux tells it.
#[cfg(any(test, not(any(windows, target_os = "macos"))))]
fn linux(model: &str, release: &str, processors: &str, memory: &str) -> Hardware {
    let after = |text: &str, name: &str, sign: char| {
        let mut lines = text.lines().filter_map(|line| line.split_once(sign));
        let found = lines.find(|(key, _)| key.trim() == name);
        found.map_or(String::new(), |(_, value)| {
            value.trim().trim_matches('"').to_owned()
        })
    };
    let kilobytes = after(memory, "MemTotal", ':');
    let kilobytes = kilobytes.split(' ').next().and_then(|it| it.parse().ok());
    let os = after(release, "PRETTY_NAME", '=');
    Hardware {
        system: System::Linux,
        model: model.trim().to_owned(),
        os: if os.is_empty() { "Linux".into() } else { os },
        chip: after(processors, "model name", ':'),
        cores: (processors.lines())
            .filter(|line| line.starts_with("processor"))
            .count() as u32,
        kinds: None,
        memory: kilobytes.unwrap_or(0) * 1024,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_computer_says_what_it_is() {
        let here = Hardware::read();
        assert!(here.cores > 0 && here.gigabytes() > 0, "{here:?}");
        assert!(!here.os.is_empty() && !here.chip.is_empty(), "{here:?}");
    }

    #[test]
    fn a_mac_has_the_name_it_was_sold_with() {
        let lines = "  | {\n      \"product-name\" = <\"MacBook Air (M1, 2020)\">\n    }";
        assert_eq!(product_name(lines), "MacBook Air (M1, 2020)");
        assert_eq!(product_name("nothing"), "");
    }

    #[test]
    fn linux_tells_it_in_files() {
        let found = linux(
            "ThinkPad X1\n",
            "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 26.04 LTS\"\n",
            "processor\t: 0\nmodel name\t: AMD Ryzen 7\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 7\n",
            "MemTotal:       16303420 kB\nMemFree: 1 kB\n",
        );
        assert_eq!(found.model, "ThinkPad X1");
        assert_eq!(found.os, "Ubuntu 26.04 LTS");
        assert_eq!(found.chip, "AMD Ryzen 7");
        assert_eq!((found.cores, found.gigabytes()), (2, 16));
        // Files that are not there.
        assert_eq!(linux("", "", "", "").os, "Linux");
    }
}
