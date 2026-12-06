//! The only code in Deleste that removes anything. It accepts only an
//! `AllowedPath`, which the core hands out after checking the item again.

use deleste_core::domain::AllowedPath;
use deleste_core::ports::Remover;
use std::fs;
use std::path::Path;

pub struct RealRemover;

impl RealRemover {
    /// The last look before removing: the thing must exist and must not be a link.
    fn not_a_link(path: &Path) -> Result<fs::Metadata, String> {
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            return Err("it is a link".to_string());
        }
        Ok(meta)
    }
}

impl Remover for RealRemover {
    fn trash(&self, path: &AllowedPath) -> Result<(), String> {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        Self::not_a_link(path.as_path())?;
        let mut context = trash::TrashContext::default();
        // Goes straight through macOS, with no extra permission prompt.
        context.set_delete_method(DeleteMethod::NsFileManager);
        context.delete(path.as_path()).map_err(|e| e.to_string())
    }

    fn delete(&self, path: &AllowedPath) -> Result<(), String> {
        let meta = Self::not_a_link(path.as_path())?;
        if meta.is_dir() {
            // Removes links found inside without following them.
            fs::remove_dir_all(path.as_path()).map_err(|e| e.to_string())
        } else if meta.is_file() {
            fs::remove_file(path.as_path()).map_err(|e| e.to_string())
        } else {
            Err("it is not a file or a folder".to_string())
        }
    }
}
