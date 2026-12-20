//! `~/.clawd-native/settings.json`.

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// The user's choices. What this version does not know stays in the file.
pub struct Settings {
    path: PathBuf,
    values: Map<String, Value>,
}

impl Settings {
    /// A file that cannot be read is renamed, so that its content is not lost.
    pub fn load(path: PathBuf) -> Self {
        let values = match fs::read(&path) {
            Ok(text) => match serde_json::from_slice(&text) {
                Ok(Value::Object(values)) => values,
                _ => {
                    crate::report(fs::rename(&path, path.with_extension("json.broken")));
                    Map::new()
                }
            },
            Err(_) => Map::new(),
        };
        Self { path, values }
    }

    /// ID of the chosen theme.
    pub fn theme(&self) -> Option<&str> {
        self.values.get("theme")?.as_str()
    }

    pub fn set_theme(&mut self, id: &str) -> io::Result<()> {
        self.values.insert("theme".into(), id.into());
        self.store()
    }

    /// Replaces the file in one step, so a crash never leaves half of it.
    fn store(&self) -> io::Result<()> {
        fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))?;
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(&self.values)?)?;
        fs::rename(&temporary, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("clawd-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn remembers_the_theme() {
        let folder = folder("settings");
        let path = folder.join("settings.json");
        assert_eq!(Settings::load(path.clone()).theme(), None);
        Settings::load(path.clone()).set_theme("dots").unwrap();
        assert_eq!(Settings::load(path.clone()).theme(), Some("dots"));

        fs::write(&path, r#"{"future": [1], "theme": "dots"}"#).unwrap();
        Settings::load(path.clone()).set_theme("pebble").unwrap();
        let text = fs::read_to_string(&path).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert!(text.contains("future") && text.contains("pebble"), "{text}");
    }

    #[test]
    fn broken_settings_file_is_kept_aside() {
        let folder = folder("settings-broken");
        let path = folder.join("settings.json");
        fs::create_dir_all(&folder).unwrap();
        fs::write(&path, "{oops").unwrap();
        let mut settings = Settings::load(path.clone());
        assert_eq!(settings.theme(), None);
        settings.set_theme("pebble").unwrap();
        let kept = fs::read_to_string(folder.join("settings.json.broken")).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(kept, "{oops");
    }
}
