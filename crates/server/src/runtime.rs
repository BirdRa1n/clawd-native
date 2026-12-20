use crate::APP;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Content {
    app: String,
    port: u16,
    owner_pid: u32,
}

/// Tells the hooks where the app listens. Dropping it removes the file, if it is still ours.
pub(crate) struct RuntimeFile {
    path: PathBuf,
    content: Content,
}

impl RuntimeFile {
    pub fn write(home: &Path, port: u16) -> io::Result<Self> {
        let folder = home.join(".clawd-native");
        fs::create_dir_all(&folder)?;
        let content = Content {
            app: APP.into(),
            port,
            owner_pid: std::process::id(),
        };
        let path = folder.join("runtime.json");
        // A hook must never read half a file.
        let draft = folder.join(format!("runtime.{}.tmp", content.owner_pid));
        let _ = fs::remove_file(&draft);
        let mut options = fs::File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options
            .open(&draft)?
            .write_all(&serde_json::to_vec(&content)?)?;
        fs::rename(&draft, &path)?;
        Ok(Self { path, content })
    }
}

impl Drop for RuntimeFile {
    fn drop(&mut self) {
        let found = fs::read(&self.path).ok();
        let found = found.and_then(|bytes| serde_json::from_slice::<Content>(&bytes).ok());
        if found.as_ref() == Some(&self.content) {
            let _ = fs::remove_file(&self.path);
        }
    }
}
