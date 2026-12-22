//! The app's own downloads, through the system's `curl`: the official theme catalog, its themes
//! and the Codex pets of a link. Only `https`, with a limit of size and time, following no
//! redirect that was not checked first.

use crate::themes;
use extras::catalog::{self, Fetched, Fetcher, MAX_REDIRECTS};
use extras::codex_pet::{self, Parcel, Remote};
use std::io::Read;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const STOPPED: &str = "stopped";

type Progress = Box<dyn FnMut(u64) + Send>;

pub struct Curl {
    program: PathBuf,
    /// Before our own arguments; only tests have any.
    first: Vec<PathBuf>,
    /// The longest a request may take.
    limit: Duration,
    stop: Arc<AtomicBool>,
    /// Told how much has come, as it comes.
    progress: Progress,
    /// `host:port:address`: the address that was checked is the one used.
    pinned: Option<String>,
}

fn system_curl() -> PathBuf {
    #[cfg(windows)]
    return platform::native::system_program("curl.exe");
    #[cfg(not(windows))]
    PathBuf::from("/usr/bin/curl")
}

impl Curl {
    pub fn new(limit: Duration) -> Self {
        Self {
            program: system_curl(),
            first: Vec::new(),
            limit,
            stop: Arc::default(),
            progress: Box::new(|_| ()),
            pinned: None,
        }
    }

    pub fn watched(mut self, stop: Arc<AtomicBool>, progress: Progress) -> Self {
        self.stop = stop;
        self.progress = progress;
        self
    }

    #[cfg(test)]
    fn through(mut self, program: PathBuf, first: Vec<PathBuf>) -> Self {
        (self.program, self.first) = (program, first);
        self
    }
}

/// For `packaging/`: downloads the pet the packages bring, checked against the catalogue that
/// comes with the app, and leaves in `out` what [`themes::Themes::install_bundled`] takes.
pub fn bundle_pet(out: &Path) -> Result<(), String> {
    let entry = themes::preferred_entry().ok_or("the catalogue has no such theme")?;
    let mut curl = Curl::new(Duration::from_secs(5 * 60));
    let archive = catalog::download(&mut curl, &entry, out)?;
    let result = themes::bundle(&archive, out, &now_iso());
    let _ = std::fs::remove_file(&archive);
    result
}

pub fn now_iso() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    extras::recap_time::iso(now.map_or(0, |now| now.as_millis() as i64))
}

impl Fetcher for Curl {
    fn get(&mut self, url: &str, max_bytes: u64, out: &Path) -> Result<Fetched, String> {
        // `-q` first: the owner's `.curlrc` could turn checks off.
        let mut curl = Command::new(&self.program);
        agents::without_window(&mut curl);
        curl.args(&self.first);
        curl.args([
            "-q",
            "-sS",
            "--proto",
            "=https",
            "--tlsv1.2",
            "-A",
            "clawd-native",
        ])
        .args([
            "--connect-timeout",
            "20",
            "--speed-limit",
            "1",
            "--speed-time",
            "30",
        ])
        .args(["--max-time", &self.limit.as_secs().to_string()])
        .args(["--max-filesize", &max_bytes.to_string()])
        .args(["-w", "%{http_code} %{redirect_url}"]);
        if let Some(pinned) = &self.pinned {
            // A proxy would look the name up again.
            curl.args(["--noproxy", "*", "--resolve", pinned]);
        }
        let mut child = (curl.arg("-o").arg(out).arg("--").arg(url))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("curl did not start: {error}"))?;
        let size = || std::fs::metadata(out).map_or(0, |file| file.len());
        let mut said = 0;
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
                break status;
            }
            let have = size();
            let why = if self.stop.load(Ordering::Relaxed) {
                Some(STOPPED.to_owned())
            } else {
                (have > max_bytes).then(|| format!("download exceeds {max_bytes} bytes"))
            };
            if let Some(why) = why {
                let _ = child.kill();
                let _ = child.wait();
                return Err(why);
            }
            if have != said {
                said = have;
                (self.progress)(have);
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let read = |pipe: Option<&mut dyn Read>| {
            let mut text = String::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(16 * 1024).read_to_string(&mut text);
            }
            text.trim().to_owned()
        };
        let answer = read(child.stdout.as_mut().map(|pipe| pipe as &mut dyn Read));
        if !status.success() {
            let why = read(child.stderr.as_mut().map(|pipe| pipe as &mut dyn Read));
            return Err(match status.code() {
                Some(63) => format!("download exceeds {max_bytes} bytes"),
                _ if why.is_empty() => format!("curl failed ({status})"),
                _ => why,
            });
        }
        if size() > max_bytes {
            return Err(format!("download exceeds {max_bytes} bytes"));
        }
        let (code, next) = answer.split_once(' ').unwrap_or((&answer, ""));
        match code.parse::<u16>() {
            Ok(200..=299) => Ok(Fetched::Body),
            Ok(300..=399) if !next.is_empty() => Ok(Fetched::Redirect(next.to_owned())),
            _ => Err(format!("HTTP {code}")),
        }
    }
}

/// The list of official themes as it is now on GitHub, checked and saved in `own`. An older one
/// than `known` is refused.
pub fn fetch_catalog(
    fetcher: &mut dyn Fetcher,
    own: &Path,
    known: Option<i64>,
    now_iso: &str,
) -> Result<serde_json::Value, String> {
    let folder = own.join("downloads");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let file = folder.join(format!("catalog.{}.part", extras::js::random_hex(4)));
    let text = follow(
        fetcher,
        catalog::CATALOG_URL,
        catalog::MAX_CATALOG_BYTES,
        &file,
        |url| catalog::check_redirect(url).map(|_| ()),
    )
    .and_then(|()| std::fs::read_to_string(&file).map_err(|error| error.to_string()));
    let _ = std::fs::remove_file(&file);
    let checked = catalog::parse_text(&text?);
    let problem = checked.errors.join("; ");
    let list = checked.valid().ok_or(problem)?;
    let version = list["catalogVersion"].as_i64().unwrap_or(0);
    if catalog::regression(version, known) {
        return Err(format!("the list is older ({version}) than the one here"));
    }
    catalog::write_cache(own, &list, now_iso);
    Ok(list)
}

fn follow(
    fetcher: &mut dyn Fetcher,
    first: &str,
    max_bytes: u64,
    out: &Path,
    mut check: impl FnMut(&str) -> Result<(), String>,
) -> Result<(), String> {
    let mut url = first.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        match fetcher.get(&url, max_bytes, out)? {
            Fetched::Body => return Ok(()),
            Fetched::Redirect(next) => {
                check(&next)?;
                url = next;
            }
        }
    }
    Err("too many redirects".into())
}

/// The pet at an address the owner agreed to: a `.zip`, or a `pet.json` with its sprite sheet
/// beside it. `folder` holds the files only while they are read.
pub fn fetch_pet(from: &Remote, folder: &Path) -> Result<Parcel, String> {
    let get = |from: &Remote, max_bytes| get_public(from, max_bytes, folder);
    pet_through(from, get)
}

fn pet_through(
    from: &Remote,
    get: impl Fn(&Remote, u64) -> Result<Vec<u8>, String>,
) -> Result<Parcel, String> {
    let path = from
        .url
        .split('?')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    if path.ends_with(".zip") {
        return Parcel::from_zip(&get(from, codex_pet::MAX_ZIP_BYTES)?);
    }
    if !path.ends_with(".json") {
        return Err("Codex Pet import URL must point to a .zip package or pet.json".into());
    }
    let manifest = get(from, codex_pet::MAX_PET_JSON_BYTES)?;
    Parcel::from_manifest(&manifest, |path| {
        get(
            &codex_pet::sheet_url(from, path)?,
            codex_pet::MAX_SHEET_BYTES,
        )
    })
}

/// Every address on the way is checked again, by name and by what the name leads to.
fn get_public(from: &Remote, max_bytes: u64, folder: &Path) -> Result<Vec<u8>, String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let file = folder.join(format!("pet.{}.part", extras::js::random_hex(4)));
    let result = (|| {
        let mut from = from.clone();
        for _ in 0..=MAX_REDIRECTS {
            let port = port_of(&from);
            let found = (from.host.as_str(), port)
                .to_socket_addrs()
                .map_err(|error| format!("{} was not found: {error}", from.host))?;
            let address = public_address(&from.host, found.map(|found| found.ip()))?;
            let mut curl = Curl::new(Duration::from_secs(120));
            curl.pinned = Some(match address {
                IpAddr::V4(address) => format!("{}:{port}:{address}", from.host),
                IpAddr::V6(address) => format!("{}:{port}:[{address}]", from.host),
            });
            match curl.get(&from.url, max_bytes, &file)? {
                Fetched::Body => return std::fs::read(&file).map_err(|error| error.to_string()),
                Fetched::Redirect(next) => from = codex_pet::remote_url(&next)?,
            }
        }
        Err("too many redirects while importing Codex Pet".into())
    })();
    let _ = std::fs::remove_file(&file);
    result
}

fn port_of(remote: &Remote) -> u16 {
    let port = catalog::parse_url(&remote.url).map(|url| url.port);
    port.and_then(|port| port.parse().ok()).unwrap_or(443)
}

/// The first address, when none of them is of the local network.
fn public_address(host: &str, found: impl Iterator<Item = IpAddr>) -> Result<IpAddr, String> {
    let found: Vec<IpAddr> = found.collect();
    if let Some(blocked) = found
        .iter()
        .find(|address| codex_pet::blocked_ip(**address))
    {
        return Err(format!(
            "blocked Codex Pet import address for {host}: {blocked}"
        ));
    }
    (found.first().copied()).ok_or_else(|| format!("Codex Pet import host did not resolve: {host}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("clawd-downloads-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        /// A stand-in for `curl`, in JavaScript: `out` is where the file goes. No test uses
        /// the network.
        fn curl(&self, does: &str) -> Curl {
            let script = self.0.join("curl.js");
            let text = format!(
                "const fs = require('fs'); const args = process.argv.slice(2);\n\
                 fs.writeFileSync(__dirname + '/args', args.join('\\n'));\n\
                 const out = args[args.indexOf('-o') + 1];\n\
                 const say = (text) => process.stdout.write(text);\n{does}\n"
            );
            std::fs::write(&script, text).unwrap();
            Curl::new(Duration::from_secs(5)).through("node".into(), vec![script])
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn what_curl_says_becomes_a_body_a_redirect_or_a_refusal() {
        let folder = Folder::new("answers");
        let out = folder.0.join("out");
        let url = "https://example.com/x";
        let mut curl = folder.curl("fs.writeFileSync(out, 'hello'); say('200 ')");
        assert_eq!(curl.get(url, 5, &out), Ok(Fetched::Body));
        assert!(curl.get(url, 4, &out).unwrap_err().contains("exceeds 4"));
        let args = std::fs::read_to_string(folder.0.join("args")).unwrap();
        let args: Vec<&str> = args.lines().collect();
        assert_eq!(args[0], "-q");
        assert!(args.windows(2).any(|pair| pair == ["--proto", "=https"]));
        assert!(!args.contains(&"-L") && !args.contains(&"-k"));
        assert_eq!(args[args.len() - 2..], ["--", url]);

        let mut curl = folder.curl("say('302 https://example.com/y')");
        let next = Fetched::Redirect("https://example.com/y".into());
        assert_eq!(curl.get(url, 5, &out), Ok(next));
        let mut curl = folder.curl("say('404 ')");
        assert_eq!(curl.get(url, 5, &out).unwrap_err(), "HTTP 404");
        let mut curl = folder.curl("console.error('no route'); process.exitCode = 7");
        assert_eq!(curl.get(url, 5, &out).unwrap_err(), "no route");
    }

    #[test]
    fn a_download_can_be_stopped_and_one_too_big_is() {
        let folder = Folder::new("stop");
        let out = folder.0.join("out");
        let stop = Arc::new(AtomicBool::new(false));
        let asked = stop.clone();
        // Stops at the first news of progress.
        let progress = Box::new(move |_| asked.store(true, Ordering::Relaxed));
        let slow = "fs.writeFileSync(out, '12345678'); setTimeout(() => {}, 20000)";
        let mut curl = folder.curl(slow).watched(stop, progress);
        assert_eq!(curl.get("https://e.com", 99, &out).unwrap_err(), STOPPED);
        let mut curl = folder.curl(slow);
        let refused = curl.get("https://e.com", 3, &out).unwrap_err();
        assert!(refused.contains("exceeds 3"));
    }

    #[test]
    fn the_list_is_saved_only_when_it_is_whole_and_not_older() {
        let folder = Folder::new("catalog");
        std::fs::write(folder.0.join("list"), catalog::SNAPSHOT).unwrap();
        let copy = "fs.copyFileSync(__dirname + '/list', out); say('200 ')";
        let now = "2026-01-02T03:04:05.000Z";
        let list = fetch_catalog(&mut folder.curl(copy), &folder.0, Some(13), now).unwrap();
        assert_eq!(list["catalogVersion"], 13);
        assert_eq!(catalog::read_cache(&folder.0).unwrap()["cachedAt"], now);
        let older = fetch_catalog(&mut folder.curl(copy), &folder.0, Some(14), now);
        assert!(older.unwrap_err().contains("older"));
        let mut away = folder.curl("say('302 https://example.com/list')");
        assert!(fetch_catalog(&mut away, &folder.0, None, now).is_err());
        let left = std::fs::read_dir(folder.0.join("downloads")).unwrap();
        assert_eq!(left.count(), 0);
    }

    #[test]
    fn a_linked_pet_is_a_zip_or_a_pet_json_with_its_sheet() {
        let asked = RefCell::new(Vec::new());
        let get = |from: &Remote, max: u64| {
            asked.borrow_mut().push((from.url.clone(), max));
            Ok(br#"{"id":"x","spritesheetPath":"sheet.png"}"#.to_vec())
        };
        let at = |url: &str| codex_pet::remote_url(url).unwrap();
        let pet = pet_through(&at("https://pets.example.com/a/pet.json"), get).unwrap();
        assert_eq!(pet.name(), "x");
        let sheet = "https://pets.example.com/a/sheet.png".to_owned();
        assert_eq!(asked.borrow()[1], (sheet, codex_pet::MAX_SHEET_BYTES));
        assert!(pet_through(&at("https://pets.example.com/a.zip"), get).is_err());
        assert!(pet_through(&at("https://pets.example.com/a.html"), get).is_err());
        assert_eq!(asked.borrow().len(), 3);
    }

    #[test]
    fn a_name_that_leads_to_the_local_network_is_refused() {
        let ip = |text: &str| text.parse::<IpAddr>().unwrap();
        let ask = |found: &[&str]| public_address("a.com", found.iter().map(|at| ip(at)));
        assert_eq!(ask(&["93.184.216.34", "1.1.1.1"]), Ok(ip("93.184.216.34")));
        assert!(ask(&["93.184.216.34", "127.0.0.1"]).is_err());
        assert!(ask(&["::ffff:10.0.0.1"]).is_err());
        assert!(ask(&[]).is_err());
        let port = |url| port_of(&codex_pet::remote_url(url).unwrap());
        assert_eq!(port("https://a.com:8443/x.zip"), 8443);
        assert_eq!(port("https://a.com/x.zip"), 443);
    }
}
