//! Reading and writing an agent's configuration file without ever leaving half of it, and the
//! copy kept from before our first change.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const BACKUP_SUFFIX: &str = ".clawd-native-backup";

/// A file as it was read.
pub(crate) struct Config {
    /// The real file, if the path is a link.
    pub path: PathBuf,
    /// `None` when there was none.
    pub before: Option<Vec<u8>>,
}

impl Config {
    pub fn read(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(before) => Ok(Self {
                path: fs::canonicalize(path)?,
                before: Some(before),
            }),
            Err(error) if error.kind() == ErrorKind::NotFound && !path.is_symlink() => Ok(Self {
                path: path.to_owned(),
                before: None,
            }),
            Err(error) => Err(error),
        }
    }

    pub fn text(&self) -> io::Result<&str> {
        let bytes = self.before.as_deref().unwrap_or_default();
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        std::str::from_utf8(bytes).map_err(|_| invalid("not UTF-8".into()))
    }

    pub fn backup_path(&self) -> PathBuf {
        let mut name = self.path.as_os_str().to_owned();
        name.push(BACKUP_SUFFIX);
        PathBuf::from(name)
    }

    /// Keeps a copy of the file as the user had it, once.
    pub fn back_up(&self) -> io::Result<()> {
        let backup = self.backup_path();
        if self.before.is_some() && !backup.exists() {
            fs::copy(&self.path, backup)?;
        }
        Ok(())
    }

    /// Writes the whole file at once, so the agent never reads half of it, and only if nobody
    /// changed it since it was read.
    pub fn replace(&self, bytes: &[u8]) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut name = self.path.as_os_str().to_owned();
        name.push(format!(".{}.tmp", std::process::id()));
        let draft = PathBuf::from(name);
        let result = self.write(&draft, bytes);
        if result.is_err() {
            let _ = fs::remove_file(&draft);
        }
        result
    }

    fn write(&self, draft: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut options = fs::File::options();
        options.write(true).create_new(true);
        // Settings can hold keys.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(draft)?;
        if self.before.is_some() {
            file.set_permissions(fs::metadata(&self.path)?.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        if fs::read(&self.path).ok() != self.before {
            return Err(io::Error::other(format!(
                "{} changed meanwhile",
                self.path.display()
            )));
        }
        fs::rename(draft, &self.path)
    }

    pub fn remove(&self) -> io::Result<()> {
        match fs::remove_file(&self.path) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

pub(crate) fn invalid(reason: String) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, reason)
}

/// For `sh`.
pub(crate) fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}
