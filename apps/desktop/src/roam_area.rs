//! `~/.clawd-native/roam-area.json`, in the format of the original's `~/.clawd/roam-area.json`.

use clawd_core::{Area, FenceRead, MAX_AREA_FILE};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub struct AreaFile {
    path: PathBuf,
}

impl AreaFile {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// One read, with what went wrong. `text` keeps the content for the `Text` read.
    pub fn read<'a>(&self, text: &'a mut String) -> FenceRead<'a> {
        match read_bounded(&self.path) {
            Ok(Some(content)) => {
                *text = content;
                FenceRead::Text(text)
            }
            Ok(None) => FenceRead::Refused,
            Err(error) if error.kind() == io::ErrorKind::NotFound => FenceRead::Missing,
            Err(_) => FenceRead::Failed,
        }
    }

    pub fn save(&self, area: Area) -> io::Result<()> {
        let Area {
            left,
            top,
            right,
            bottom,
        } = area.rounded();
        let json = serde_json::json!({
            "enabled": true, "left": left, "top": top, "right": right, "bottom": bottom,
        });
        self.write(&json)
    }

    /// Writes `enabled: false`, as the original does.
    pub fn remove(&self) -> io::Result<()> {
        self.write(&serde_json::json!({ "enabled": false }))
    }

    /// In one step, readable only by the owner.
    fn write(&self, json: &serde_json::Value) -> io::Result<()> {
        fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))?;
        let temporary = self.path.with_extension("json.tmp");
        let _ = fs::remove_file(&temporary);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        // On Windows the owner's folder already keeps others out.
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options.open(&temporary)?;
        file.write_all(format!("{}\n", serde_json::to_string_pretty(json)?).as_bytes())?;
        file.sync_all()?;
        drop(file);
        #[cfg(unix)]
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600))?;
        fs::rename(&temporary, &self.path)
    }
}

/// `None` for anything but a regular file of at most 64 KiB. Opening does not wait on a pipe.
fn read_bounded(path: &Path) -> io::Result<Option<String>> {
    // Windows does not open a folder at all.
    if fs::metadata(path)?.is_dir() {
        return Ok(None);
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NONBLOCK);
    let file = options.open(path)?;
    let before = file.metadata()?;
    if !before.is_file() || before.len() > MAX_AREA_FILE {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    Read::by_ref(&mut &file)
        .take(MAX_AREA_FILE + 1)
        .read_to_end(&mut bytes)?;
    let after = File::metadata(&file)?;
    let size = bytes.len() as u64;
    if size > MAX_AREA_FILE || after.len() != before.len() || after.len() != size {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clawd_core::{Fence, FenceStatus};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("clawd-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn status(file: &AreaFile, fence: &mut Fence) -> FenceStatus {
        let mut text = String::new();
        fence.read(file.read(&mut text));
        fence.status()
    }

    #[test]
    fn saves_like_the_original() {
        let folder = folder("area-save");
        let file = AreaFile::new(folder.join("roam-area.json"));
        let mut fence = Fence::new();
        assert_eq!(
            status(&file, &mut fence),
            FenceStatus::Off,
            "missing at first"
        );
        let area = Area {
            left: 0.25,
            top: 1.0 / 7.0,
            right: 0.75,
            bottom: 1.0,
        };
        file.save(area).unwrap();
        #[cfg(unix)]
        let mode = (fs::metadata(folder.join("roam-area.json")).unwrap())
            .permissions()
            .mode();
        let text = fs::read_to_string(folder.join("roam-area.json")).unwrap();
        assert_eq!(status(&file, &mut fence), FenceStatus::On(area.rounded()));
        file.remove().unwrap();
        let off = status(&file, &mut fence);
        fs::remove_dir_all(&folder).unwrap();
        #[cfg(unix)]
        assert_eq!(mode & 0o777, 0o600);
        assert!(text.contains("\"top\": 0.142857"), "{text}");
        assert_eq!(off, FenceStatus::Off);
    }

    #[test]
    fn refuses_what_is_not_a_small_file() {
        let folder = folder("area-refuse");
        let path = folder.join("roam-area.json");
        let file = AreaFile::new(path.clone());
        fs::create_dir(&path).unwrap();
        let mut text = String::new();
        let folder_read = matches!(file.read(&mut text), FenceRead::Refused);
        fs::remove_dir(&path).unwrap();
        let mut big = br#"{"enabled": true}"#.to_vec();
        big.resize(MAX_AREA_FILE as usize + 1, b' ');
        fs::write(&path, big).unwrap();
        let big_read = matches!(file.read(&mut text), FenceRead::Refused);
        fs::remove_dir_all(&folder).unwrap();
        assert!(folder_read);
        assert!(big_read);
    }
}
