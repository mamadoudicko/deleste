//! Hugging Face: one folder per downloaded model or dataset in
//! `~/.cache/huggingface/hub`, named like `models--publisher--name`.

use super::{dirs, model, models_and_other, Agent, Found, Live};
use crate::domain::{hugging_face_hub, Tool};
use crate::ports::Ports;
use std::path::{Path, PathBuf};

pub struct HuggingFace;

impl Agent for HuggingFace {
    fn tool(&self) -> Tool {
        Tool::HuggingFace
    }

    fn find(&self, ports: Ports, home: &Path, _live: &Live) -> Found {
        let hub = hugging_face_hub(home);
        let items = dirs(ports, &hub)
            .into_iter()
            .filter_map(|folder| {
                let name = download_name(&folder.name)?;
                Some(model(
                    ports,
                    home,
                    Tool::HuggingFace,
                    &hub,
                    folder.path,
                    &name,
                ))
            })
            .collect();
        Found {
            items,
            worktrees: Vec::new(),
        }
    }

    fn footprint(
        &self,
        ports: Ports,
        home: &Path,
        _worktrees: &[PathBuf],
    ) -> Vec<(&'static str, u64)> {
        models_and_other(ports, &home.join(".cache/huggingface"), "hub")
    }
}

/// `models--publisher--name` reads as `Model publisher/name`. Folders that are
/// neither a model nor a dataset are not downloads and are never listed.
fn download_name(folder: &str) -> Option<String> {
    if let Some(model) = folder.strip_prefix("models--") {
        return Some(format!("Model {}", model.replace("--", "/")));
    }
    let dataset = folder.strip_prefix("datasets--")?;
    Some(format!("Dataset {}", dataset.replace("--", "/")))
}
