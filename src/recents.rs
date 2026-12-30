use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_RECENTS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentProgram {
    pub title: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecentStore {
    pub items: Vec<RecentProgram>,
    pub last_dir: Option<PathBuf>,
}

impl RecentStore {
    fn file_path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|dir| dir.join(env!("CARGO_PKG_NAME")).join("recents.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::file_path() else {
            return Self::default();
        };

        fs::read_to_string(path)
            .ok()
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::file_path().ok_or("Could not resolve local data directory")?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|err| err.to_string())?;
        fs::write(path, json).map_err(|err| err.to_string())
    }

    pub fn record(&mut self, path: &Path) {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());

        if let Some(parent) = canonical.parent() {
            self.last_dir = Some(parent.to_path_buf());
        }

        self.items.retain(|entry| entry.path != canonical);

        let title = canonical
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown Program")
            .to_string();

        let entry = RecentProgram {
            title,
            path: canonical,
        };
        self.items.insert(0, entry);
        self.items.truncate(MAX_RECENTS);
    }

    pub fn remove(&mut self, path: &Path) {
        self.items.retain(|item| item.path != path);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}
