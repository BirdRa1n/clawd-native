//! Theme folders, and their drawings converted to layers.
//!
//! An outside theme is converted by a second process: its memory goes away with it, and a drawing
//! that crashes or never ends cannot take the pet down.

use crate::pictures::{convert_picture, is_picture};
use crate::{MAX_JSON_BYTES, Theme};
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
const CONVERTER: u32 = 5;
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
    read_variant(folder, None)
}

/// As `read`, with one of its variants: `None` or an unknown one is the default.
pub fn read_variant(folder: &Path, variant: Option<&str>) -> Result<Theme, String> {
    read_look(folder, variant, None)
}

/// As `read_variant`, with the owner's changes to this theme.
pub fn read_look(
    folder: &Path,
    variant: Option<&str>,
    overrides: Option<&serde_json::Value>,
) -> Result<Theme, String> {
    let id = folder.file_name().and_then(|name| name.to_str());
    let json = read_inside(folder, Path::new("theme.json"), MAX_JSON_BYTES)
        .map_err(|error| format!("theme.json: {error}"))?;
    let theme = crate::parse_look(id.unwrap_or_default(), &json, variant, overrides)
        .map_err(|errors| summary(&errors))?;
    let files = theme.files();
    if files.len() > MAX_DRAWINGS {
        return Err(format!("more than {MAX_DRAWINGS} drawings"));
    }
    let problems: Vec<String> = (files.iter())
        .filter_map(|file| {
            let problem = if !is_drawing(file) {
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

fn is_drawing(file: &str) -> bool {
    let extension = Path::new(file).extension().and_then(|end| end.to_str());
    EXTENSIONS.contains(&extension.unwrap_or_default().to_lowercase().as_str())
}

/// Every drawing in the theme's folder, used or not, by name: the ones the owner can pick.
pub fn drawings(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder.join(DRAWINGS)).into_iter().flatten();
    let names = files.flatten().filter_map(|file| {
        let name = file.file_name().into_string().ok()?;
        let good = !name.starts_with('.')
            && is_drawing(&name)
            && find_inside(folder, &Path::new(DRAWINGS).join(&name)).is_ok();
        good.then_some(name)
    });
    let mut names: Vec<String> = names.take(MAX_FILES).collect();
    names.sort_unstable();
    names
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
    convert_look(folder, out, false)
}

/// As `convert_all`, from the theme's dark drawings when `dark`. A theme without a usable dark
/// look is an error then.
pub fn convert_look(folder: &Path, out: &Path, dark: bool) -> Result<Vec<String>, String> {
    let drawings = match dark {
        false => DRAWINGS.to_string(),
        true => dark_assets(folder)?.ok_or("the theme has no dark look")?,
    };
    let theme = read(folder)?;
    // Every variant's drawings, each measured as that variant shows it.
    let mut themes = vec![theme.clone()];
    for variant in theme
        .variants
        .iter()
        .filter(|variant| variant.id != theme.variant)
    {
        themes.push(read_variant(folder, Some(&variant.id))?);
    }
    let mut seen = std::collections::BTreeSet::new();
    let files = themes.iter().flat_map(|theme| {
        let files = theme.files().into_iter().map(String::from);
        files.map(move |file| (file, theme))
    });
    let files: Vec<(String, &Theme)> = files
        .filter(|(file, _)| seen.insert(file.clone()))
        .collect();
    if files.len() > MAX_DRAWINGS {
        return Err(format!("more than {MAX_DRAWINGS} drawings"));
    }
    convert_files(folder, &drawings, &files, out)
}

/// Converts these drawings alone, for the owner to use in place of the theme's.
pub fn convert_only(folder: &Path, out: &Path, dark: bool, only: &[String]) -> Result<(), String> {
    let drawings = match dark {
        false => DRAWINGS.to_string(),
        true => dark_assets(folder)?.ok_or("the theme has no dark look")?,
    };
    let theme = read(folder)?;
    let files: Vec<_> = only.iter().map(|file| (file.clone(), &theme)).collect();
    convert_files(folder, &drawings, &files, out).map(drop)
}

/// Converts a drawing of the app that is of no theme to `out`, and returns what gets lost.
pub fn convert_drawing(
    svg: &Path,
    out: &Path,
    pixels_per_unit: f64,
) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(svg).map_err(|error| error.to_string())?;
    let drawing = convert_at(&text, |_| pixels_per_unit, None, &Limits::default(), &[])
        .map_err(|error| error.to_string())?;
    let write = || -> io::Result<()> {
        fs::create_dir_all(out)?;
        for (name, png) in &drawing.images {
            fs::write(out.join(name), png)?;
        }
        fs::write(out.join("clip.json"), serde_json::to_vec(&drawing.clip)?)
    };
    write().map_err(|error| error.to_string())?;
    Ok(drawing.warnings)
}

fn convert_files(
    folder: &Path,
    drawings: &str,
    files: &[(String, &Theme)],
    out: &Path,
) -> Result<Vec<String>, String> {
    let assets = folder.join(drawings);
    let mut warnings = Vec::new();
    for (file, theme) in files {
        let file = file.as_str();
        let problem = |error: &dyn std::fmt::Display| format!("{file}: {error}");
        let name = Path::new(drawings).join(file);
        let bytes = read_bytes(folder, &name, MAX_PICTURE_BYTES).map_err(|e| problem(&e))?;
        let scale = |view_box| pixels_per_unit(theme, file, view_box);
        let targets = theme.targets();
        // The name of a file can be wrong.
        let (clip, images, lost) = if is_picture(&bytes) {
            let picture = convert_picture(&bytes, scale).map_err(|error| problem(&error))?;
            (picture.clip, picture.images, Vec::new())
        } else {
            let svg = utf8(bytes, MAX_SVG_BYTES).map_err(|error| problem(&error))?;
            let drawing = convert_at(&svg, scale, Some(&assets), &Limits::default(), &targets)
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

/// The folder of a theme's dark drawings, as upstream `theme-appearance.js` checks it:
/// `appearance.dark.assetsDir` names one plain folder beside `assets/`, and every file of
/// `assets/` has a real file of the same name inside it. `None` when the theme declares no dark
/// look; an error says why a declared one cannot be used.
pub fn dark_assets(folder: &Path) -> Result<Option<String>, String> {
    let json = read_inside(folder, Path::new("theme.json"), MAX_JSON_BYTES)
        .map_err(|error| format!("theme.json: {error}"))?;
    let raw: serde_json::Value = serde_json::from_str(&json).map_err(|error| error.to_string())?;
    let appearance = match raw.get("appearance") {
        None | Some(serde_json::Value::Null) => return Ok(None),
        Some(appearance) => appearance
            .as_object()
            .ok_or("appearance must be an object")?,
    };
    let dark = (appearance.get("dark").and_then(|dark| dark.as_object()))
        .ok_or("appearance.dark must be an object")?;
    let name = dark
        .get("assetsDir")
        .and_then(|dir| dir.as_str())
        .unwrap_or_default();
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let first = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric());
    if !first || name.len() > 64 || !name.chars().all(plain) {
        return Err("appearance.dark.assetsDir must be a single directory name".into());
    }
    if name.eq_ignore_ascii_case(DRAWINGS) {
        return Err("appearance.dark.assetsDir must not reuse assets/".into());
    }
    let real_folder = |dir: &Path| {
        fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir() && !meta.file_type().is_symlink())
    };
    let (light, dark) = (folder.join(DRAWINGS), folder.join(name));
    if !real_folder(&light) {
        return Err("assets/ is not a real directory".into());
    }
    if !real_folder(&dark) {
        return Err(format!("{name}/ is not a real directory"));
    }
    let dark_root = fs::canonicalize(&dark).map_err(|_| format!("{name}/ cannot be resolved"))?;
    for relative in plain_files(&light) {
        let mirrored = dark.join(&relative);
        let is_file = fs::symlink_metadata(&mirrored)
            .is_ok_and(|meta| meta.is_file() && !meta.file_type().is_symlink());
        let shown = relative.display();
        if !is_file {
            return Err(format!("{name}/ is missing {shown}"));
        }
        let inside = fs::canonicalize(&mirrored).is_ok_and(|real| real.starts_with(&dark_root));
        if !inside {
            return Err(format!("{name}/{shown} escapes the theme package"));
        }
    }
    Ok(Some(name.to_string()))
}

/// Paths of the real files below `root`, relative to it. Links are left out.
fn plain_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(relative) = folders.pop() {
        let Ok(entries) = fs::read_dir(root.join(&relative)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = relative.join(entry.file_name());
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push(path),
                Ok(kind) if kind.is_file() => files.push(path),
                _ => {}
            }
        }
    }
    files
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
    fill(theme, cache, |unfinished| {
        wait_for(converter(theme, unfinished), limit)
    })
}

/// Puts drawings that were converted before, each in its own folder of `clips`, in the cache of
/// this theme. They must be of the same version of the theme, which cannot be checked here.
pub fn adopt(theme: &Path, cache: &Path, clips: &Path) -> Result<PathBuf, String> {
    fill(theme, cache, |unfinished| {
        let copy = || -> io::Result<()> {
            for file in plain_files(clips) {
                let target = unfinished.join(&file);
                if let Some(folder) = target.parent() {
                    fs::create_dir_all(folder)?;
                }
                fs::copy(clips.join(&file), target)?;
            }
            Ok(())
        };
        copy().map_err(|error| error.to_string())
    })
}

/// The theme's folder in the cache, with what `make` writes in the folder it is given if the
/// theme is not there yet.
fn fill(
    theme: &Path,
    cache: &Path,
    make: impl FnOnce(&Path) -> Result<(), String>,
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
        make(&unfinished)?;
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

/// Adds drawings that the theme does not use to `clips`, its converted folder. The process that
/// `converter` describes gets the folder to write them to.
pub fn prepare_more(
    clips: &Path,
    files: &[String],
    limit: Duration,
    converter: impl FnOnce(&Path) -> Command,
) -> Result<(), String> {
    let failed = |error: io::Error| error.to_string();
    let cache = clips.parent().ok_or("the cache has no folder")?;
    let attempt = ATTEMPTS.fetch_add(1, Ordering::Relaxed);
    let unfinished = cache.join(format!(".new-{}-{attempt}-more", std::process::id()));
    remove_abandoned(cache);
    let run = || -> Result<(), String> {
        fs::create_dir_all(&unfinished).map_err(failed)?;
        wait_for(converter(&unfinished), limit)?;
        let _turn = REPLACING.lock().unwrap_or_else(PoisonError::into_inner);
        for file in files {
            let done = clips.join(file);
            if !done.join("clip.json").is_file() {
                remove(&done).map_err(failed)?;
                fs::rename(unfinished.join(file), done).map_err(failed)?;
            }
        }
        Ok(())
    };
    let result = run();
    let _ = remove(&unfinished);
    result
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
        // Windows gives a crash a code of its own, such as 0xC0000005.
        Some(code) if cfg!(windows) && code < 0 => Err("the conversion crashed".into()),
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
    // The whole package: the dark drawings live beside `assets/`.
    let mut files = Vec::new();
    let mut folders = vec![theme.to_path_buf()];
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
