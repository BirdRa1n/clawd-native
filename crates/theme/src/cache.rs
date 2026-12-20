//! Theme folders, and their drawings converted to layers.
//!
//! An outside theme is converted by a second process: its memory goes away with it, and a drawing
//! that crashes or never ends cannot take the pet down.

use crate::pictures::{convert_picture, is_picture};
use crate::{MAX_JSON_BYTES, Theme, parse};
use clawd_core::State;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};
use std::time::{Duration, UNIX_EPOCH};
use svg2anim::{Limits, convert_at};

/// Side of the pet's window the themes' layout is measured against, in points. The window can
/// be larger or smaller: everything scales with it.
pub const WINDOW: f64 = 240.0;
/// Pixels per point of a 240-point window: sharp on a Retina display up to a 480-point window.
const PIXELS_PER_POINT: f64 = 4.0;

/// Goes up when the same drawing gives another result.
const CONVERTER: u32 = 3;
const COMPLETE: &str = "complete";
const DRAWINGS: &str = "assets";
const MAX_DRAWINGS: usize = 200;
const EXTENSIONS: [&str; 7] = ["svg", "gif", "apng", "webp", "png", "jpg", "jpeg"];
const MAX_SVG_BYTES: usize = 8 * 1024 * 1024;
const MAX_PICTURE_BYTES: usize = 40 * 1024 * 1024;
/// Files that are looked at for changes.
const MAX_FILES: usize = 5_000;
const MAX_MESSAGE_BYTES: u64 = 4_096;
const ABANDONED: Duration = Duration::from_secs(3600);
static ATTEMPTS: AtomicU32 = AtomicU32::new(0);
static REPLACING: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub problem: Option<String>,
}

/// The themes in a folder, by name.
pub fn list(themes: &Path) -> Vec<Listed> {
    let folders = fs::read_dir(themes).into_iter().flatten().flatten();
    let mut listed: Vec<Listed> = folders
        .filter(|folder| folder.path().is_dir())
        .filter_map(|folder| {
            let id = folder.file_name().into_string().ok()?;
            is_id(&id).then(|| match read(&folder.path()) {
                Ok(theme) => Listed {
                    id,
                    name: theme.name,
                    problem: None,
                },
                Err(problem) => Listed {
                    name: id.clone(),
                    id,
                    problem: Some(problem),
                },
            })
        })
        .collect();
    listed.sort_by_cached_key(|theme| (theme.name.to_lowercase(), theme.id.clone()));
    listed
}

/// A theme by its ID, which is the name of its folder.
pub fn open(themes: &Path, id: &str) -> Result<(Theme, PathBuf), String> {
    if !is_id(id) {
        return Err(format!("\"{id}\" is not the name of a theme folder"));
    }
    let folder = themes.join(id);
    Ok((read(&folder)?, folder))
}

/// Reads and checks a theme folder. The error is for people.
pub fn read(folder: &Path) -> Result<Theme, String> {
    let id = folder.file_name().and_then(|name| name.to_str());
    let json = read_inside(folder, Path::new("theme.json"), MAX_JSON_BYTES)
        .map_err(|error| format!("theme.json: {error}"))?;
    let theme = parse(id.unwrap_or_default(), &json).map_err(|errors| summary(&errors))?;
    let files = theme.files();
    if files.len() > MAX_DRAWINGS {
        return Err(format!("more than {MAX_DRAWINGS} drawings"));
    }
    let problems: Vec<String> = (files.iter())
        .filter_map(|file| {
            let extension = Path::new(file).extension().and_then(|end| end.to_str());
            let extension = extension.unwrap_or_default().to_lowercase();
            let problem = if !EXTENSIONS.contains(&extension.as_str()) {
                "not an SVG, GIF, APNG, WebP, PNG or JPG".to_string()
            } else {
                find_inside(folder, &Path::new(DRAWINGS).join(file))
                    .err()?
                    .to_string()
            };
            Some(format!("{file}: {problem}"))
        })
        .collect();
    if problems.is_empty() {
        Ok(theme)
    } else {
        Err(summary(&problems))
    }
}

/// Short enough for a message on screen.
fn summary(problems: &[String]) -> String {
    const LINES: usize = 5;
    const LETTERS: usize = 200;
    let shown =
        problems
            .iter()
            .take(LINES)
            .map(|problem| match problem.char_indices().nth(LETTERS) {
                Some((end, _)) => format!("{}…", &problem[..end]),
                None => problem.clone(),
            });
    let mut lines: Vec<String> = shown.collect();
    if problems.len() > LINES {
        lines.push(format!("and {} more", problems.len() - LINES));
    }
    lines.join("\n")
}

/// Converts every drawing of a theme to `out/<file name>/`, and returns what gets lost.
pub fn convert_all(folder: &Path, out: &Path) -> Result<Vec<String>, String> {
    let theme = read(folder)?;
    let assets = folder.join(DRAWINGS);
    let mut warnings = Vec::new();
    for file in theme.files() {
        let problem = |error: &dyn std::fmt::Display| format!("{file}: {error}");
        let name = Path::new(DRAWINGS).join(file);
        let bytes = read_bytes(folder, &name, MAX_PICTURE_BYTES).map_err(|e| problem(&e))?;
        let scale = |view_box| pixels_per_unit(&theme, file, view_box);
        // The name of a file can be wrong.
        let (clip, images, lost) = if is_picture(&bytes) {
            let picture = convert_picture(&bytes, scale).map_err(|error| problem(&error))?;
            (picture.clip, picture.images, Vec::new())
        } else {
            let svg = utf8(bytes, MAX_SVG_BYTES).map_err(|error| problem(&error))?;
            let drawing = convert_at(&svg, scale, Some(&assets), &Limits::default())
                .map_err(|error| problem(&error))?;
            (drawing.clip, drawing.images, drawing.warnings)
        };
        let write = || -> io::Result<()> {
            let target = out.join(file);
            fs::create_dir_all(&target)?;
            for (name, png) in &images {
                fs::write(target.join(name), png)?;
            }
            fs::write(target.join("clip.json"), serde_json::to_vec(&clip)?)
        };
        write().map_err(|error| problem(&error))?;
        warnings.extend(lost.iter().map(|warning| problem(warning)));
    }
    Ok(warnings)
}

/// What the largest use of a drawing needs.
fn pixels_per_unit(theme: &Theme, file: &str, [_, _, width, height]: [f64; 4]) -> f64 {
    let scales = State::ALL.into_iter().map(|state| {
        let [_, _, across, down] = theme.canvas_rect(state, file, WINDOW);
        (across / width).min(down / height)
    });
    scales.fold(0.0, f64::max) * PIXELS_PER_POINT
}

/// Folder with the converted theme, if it is complete and up to date.
pub fn cached(theme: &Path, cache: &Path) -> Option<PathBuf> {
    let folder = cache.join(theme.file_name()?);
    let key = fs::read_to_string(folder.join(COMPLETE)).ok()?;
    (key == fingerprint(theme)).then_some(folder)
}

/// The folder with the converted theme. If it is not in the cache, waits for the process that
/// `converter` describes, given the theme and where to write it, for `limit` at most.
pub fn prepare(
    theme: &Path,
    cache: &Path,
    limit: Duration,
    converter: impl FnOnce(&Path, &Path) -> Command,
) -> Result<PathBuf, String> {
    if let Some(folder) = cached(theme, cache) {
        return Ok(folder);
    }
    let files = read(theme)?;
    let name = theme.file_name().unwrap_or_default();
    let finished = cache.join(name);
    // Another attempt may be running.
    let attempt = ATTEMPTS.fetch_add(1, Ordering::Relaxed);
    let mut unfinished = OsString::from(format!(".new-{}-{attempt}-", std::process::id()));
    unfinished.push(name);
    let unfinished = cache.join(unfinished);
    remove_abandoned(cache);
    let key = fingerprint(theme);

    let run = || -> Result<(), String> {
        let failed = |error: io::Error| error.to_string();
        remove(&unfinished).map_err(failed)?;
        fs::create_dir_all(&unfinished).map_err(failed)?;
        wait_for(converter(theme, &unfinished), limit)?;
        let converted = |file: &&str| unfinished.join(file).join("clip.json").is_file();
        if !files.files().iter().all(converted) {
            return Err("the result of the conversion is incomplete".into());
        }
        fs::write(unfinished.join(COMPLETE), key).map_err(failed)?;
        let _turn = REPLACING.lock().unwrap_or_else(PoisonError::into_inner);
        if cached(theme, cache).is_some() {
            // Another attempt was faster, and the pet may be reading its result.
            return remove(&unfinished).map_err(failed);
        }
        remove(&finished).map_err(failed)?;
        fs::rename(&unfinished, &finished).map_err(failed)
    };
    let result = run();
    if result.is_err() {
        // The first error says more.
        let _ = remove(&unfinished);
    }
    result.map(|()| finished)
}

/// The error is what the process wrote, if it ended by itself.
fn wait_for(mut command: Command, limit: Duration) -> Result<(), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let (done, ended) = mpsc::channel();
    let mut stderr = child.stderr.take().expect("it is piped");
    std::thread::spawn(move || {
        let mut message = Vec::new();
        let _ = (&mut stderr)
            .take(MAX_MESSAGE_BYTES)
            .read_to_end(&mut message);
        // Ends when the process does.
        let _ = io::copy(&mut stderr, &mut io::sink());
        let _ = done.send(message);
    });
    let message = ended.recv_timeout(limit);
    if message.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    let Ok(message) = message else {
        return Err("the conversion took too long".into());
    };
    match status.code() {
        Some(0) => Ok(()),
        Some(_) => Err(String::from_utf8_lossy(&message).trim().to_string()),
        None => Err("the conversion crashed".into()),
    }
}

/// What a program that ended in the middle of a conversion left.
fn remove_abandoned(cache: &Path) {
    for entry in fs::read_dir(cache).into_iter().flatten().flatten() {
        let old = || entry.metadata().ok()?.modified().ok()?.elapsed().ok();
        if entry.file_name().as_encoded_bytes().starts_with(b".new-")
            && old().is_some_and(|age| age > ABANDONED)
        {
            // It is tried again next time.
            let _ = remove(&entry.path());
        }
    }
}

fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Changes when a file of the theme does.
fn fingerprint(theme: &Path) -> String {
    let mut files = vec![theme.join("theme.json")];
    let mut folders = vec![theme.join(DRAWINGS)];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if files.len() + folders.len() >= MAX_FILES {
                break;
            }
            // Finder writes `.DS_Store` files when it shows a folder.
            if entry.file_name().as_encoded_bytes().starts_with(b".") {
                continue;
            }
            // Links to folders are not followed, they could go round in circles.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(entry.path());
            } else {
                files.push(entry.path());
            }
        }
    }
    files.sort_unstable();
    let mut text = format!("converter {CONVERTER}\n");
    for file in files {
        let Ok(found) = fs::metadata(&file) else {
            continue;
        };
        let changed = found.modified().ok();
        let changed = changed.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
        let nanos = changed.unwrap_or_default().as_nanos();
        let name = file.strip_prefix(theme).unwrap_or(&file);
        let _ = writeln!(text, "{name:?} {} {nanos}", found.len());
    }
    text
}

/// A sound that comes with the theme.
pub fn find_sound(theme: &Path, name: &str) -> Option<PathBuf> {
    find_inside(theme, &Path::new("sounds").join(name)).ok()
}

/// Not hidden, and nothing that could lead to another folder.
fn is_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\', '\0'])
}

/// A normal file of the theme, links followed.
fn find_inside(theme: &Path, name: &Path) -> io::Result<PathBuf> {
    let error = |text: &str| Err(io::Error::other(text));
    let Ok(found) = theme.join(name).canonicalize() else {
        return error("there is no such file");
    };
    if !found.starts_with(theme.canonicalize()?) {
        return error("it is outside the theme's folder");
    }
    // Anything else could keep us waiting.
    if !fs::metadata(&found)?.is_file() {
        return error("it is not a file");
    }
    Ok(found)
}

fn read_inside(theme: &Path, name: &Path, max_bytes: usize) -> io::Result<String> {
    utf8(read_bytes(theme, name, max_bytes)?, max_bytes)
}

fn read_bytes(theme: &Path, name: &Path, max_bytes: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let file = fs::File::open(find_inside(theme, name)?)?;
    file.take(max_bytes as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(too_large(max_bytes));
    }
    Ok(bytes)
}

fn utf8(bytes: Vec<u8>, max_bytes: usize) -> io::Result<String> {
    if bytes.len() > max_bytes {
        return Err(too_large(max_bytes));
    }
    String::from_utf8(bytes).map_err(|_| io::Error::other("not a file of a known kind"))
}

fn too_large(max_bytes: usize) -> io::Error {
    io::Error::other(format!("larger than {max_bytes} bytes"))
}
