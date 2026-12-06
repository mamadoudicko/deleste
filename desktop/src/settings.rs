//! What the user chose, kept in one small file on this Mac.
//! Nothing else reads or writes that file.

use deleste_core::watch::WatchState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Every field has a default, so a file from an older version still loads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Tell the user when free space is low, and start at login to do so.
    pub watch: bool,
    /// Free space to keep. `None` means the default for this disk.
    pub floor_bytes: Option<u64>,
    /// Delete outright instead of moving to the Trash. On until the user turns it off.
    pub permanent: bool,
    /// Not a choice: where the background watch got to.
    pub state: WatchState,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            watch: false,
            floor_bytes: None,
            permanent: true,
            state: WatchState::default(),
        }
    }
}

impl Settings {
    /// A missing or unreadable file gives the defaults.
    pub fn load(data_dir: &Path) -> Self {
        fs::read(path(data_dir))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Written beside the file and then moved over it, so a crash can't leave half a file.
    pub fn save(&self, data_dir: &Path) {
        let Ok(json) = serde_json::to_vec_pretty(self) else {
            return;
        };
        let _ = fs::create_dir_all(data_dir);
        let draft = data_dir.join("settings.json.new");
        if fs::write(&draft, json).is_ok() {
            let _ = fs::rename(draft, path(data_dir));
        }
    }
}

pub(crate) fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}
