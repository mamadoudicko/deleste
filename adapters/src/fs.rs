//! The disk, read-only. Nothing here follows a link or changes a file.

use deleste_core::domain::Disk;
use deleste_core::ports::{Entry, EntryKind, Fs};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

pub struct RealFs {
    home: PathBuf,
}

impl RealFs {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
        }
    }
}

fn kind_of(meta: &fs::Metadata) -> EntryKind {
    let file_type = meta.file_type();
    if file_type.is_symlink() {
        return EntryKind::Symlink;
    }
    if file_type.is_dir() {
        return EntryKind::Dir;
    }
    EntryKind::File
}

impl Fs for RealFs {
    fn list(&self, dir: &Path) -> Vec<Entry> {
        let Ok(read) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut entries: Vec<Entry> = read
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let meta = fs::symlink_metadata(&path).ok()?;
                Some(Entry {
                    name: e.file_name().to_string_lossy().into_owned(),
                    path,
                    kind: kind_of(&meta),
                })
            })
            .collect();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        entries
    }

    fn kind(&self, path: &Path) -> Option<EntryKind> {
        fs::symlink_metadata(path).ok().map(|m| kind_of(&m))
    }

    fn is_missing(&self, path: &Path) -> bool {
        matches!(fs::symlink_metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
    }

    fn newest_change(&self, dir: &Path, skip: &[PathBuf]) -> Option<i64> {
        // A work copy with more entries than this is too large to judge, so it stays.
        const LIMIT: usize = 200_000;
        let mut newest = fs::symlink_metadata(dir).ok()?.mtime();
        let mut pending = vec![dir.to_path_buf()];
        let mut seen = 0;
        while let Some(next) = pending.pop() {
            for entry in fs::read_dir(&next).ok()?.flatten() {
                let path = entry.path();
                if skip.contains(&path) {
                    continue;
                }
                seen += 1;
                if seen > LIMIT {
                    return None;
                }
                let meta = fs::symlink_metadata(&path).ok()?;
                newest = newest.max(meta.mtime());
                if meta.is_dir() {
                    pending.push(path);
                }
            }
        }
        Some(newest)
    }

    fn mtime(&self, path: &Path) -> Option<i64> {
        fs::symlink_metadata(path).ok().map(|m| m.mtime())
    }

    /// Space taken on disk, counted in blocks the way Finder does.
    /// Links are not followed, and a file with several names is counted once.
    fn size(&self, path: &Path) -> u64 {
        let mut total = 0;
        let mut seen = HashSet::new();
        let mut pending = vec![path.to_path_buf()];
        while let Some(next) = pending.pop() {
            let Ok(meta) = fs::symlink_metadata(&next) else {
                continue;
            };
            if meta.nlink() > 1 && !meta.is_dir() && !seen.insert((meta.dev(), meta.ino())) {
                continue;
            }
            total += meta.blocks() * 512;
            if meta.is_dir() {
                if let Ok(read) = fs::read_dir(&next) {
                    pending.extend(read.flatten().map(|e| e.path()));
                }
            }
        }
        total
    }

    fn head(&self, path: &Path, max: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        if let Ok(file) = open_file(path) {
            let _ = file.take(max as u64).read_to_end(&mut bytes);
        }
        bytes
    }

    fn tail(&self, path: &Path, max: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        if let Ok(mut file) = open_file(path) {
            let len = file.metadata().map(|m| m.len()).unwrap_or(0);
            if file
                .seek(SeekFrom::Start(len.saturating_sub(max as u64)))
                .is_ok()
            {
                let _ = file.take(max as u64).read_to_end(&mut bytes);
            }
        }
        bytes
    }

    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        fs::canonicalize(path).ok()
    }

    /// The volume the home folder is on. `available` counts space macOS can
    /// clear on demand, so it matches the figure Finder shows.
    fn disk(&self) -> Disk {
        let Ok(disks) = Disks::new_with_refreshed_list() else {
            return Disk::default();
        };
        disks
            .iter()
            .filter(|d| self.home.starts_with(d.mount_point()))
            .max_by_key(|d| d.mount_point().components().count())
            .map(|d| Disk {
                total: d.total_space(),
                available: d.available_space(),
            })
            .unwrap_or_default()
    }
}

/// Opens a regular file only: never a link, a pipe or a device.
fn open_file(path: &Path) -> std::io::Result<fs::File> {
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    fs::File::open(path)
}
