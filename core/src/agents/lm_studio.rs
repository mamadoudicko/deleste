//! LM Studio: one folder per model, grouped by publisher, in
//! `~/.lmstudio/models` (older versions: `~/.cache/lm-studio/models`).

use super::{dirs, model, models_and_other, Agent, Found, Live, MODELS};
use crate::domain::{lm_studio_models, Item, Tool};
use crate::ports::Ports;
use std::path::{Path, PathBuf};

pub struct LmStudio;

impl Agent for LmStudio {
    fn tool(&self) -> Tool {
        Tool::LmStudio
    }

    fn find(&self, ports: Ports, home: &Path, _live: &Live) -> Found {
        let items = [lm_studio_models(home), older_models(home)]
            .iter()
            .flat_map(|root| models_in(ports, home, root))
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
        let mut out = models_and_other(ports, &home.join(".lmstudio"), "models");
        out.push((MODELS, ports.fs.size(&older_models(home))));
        out
    }
}

fn older_models(home: &Path) -> PathBuf {
    home.join(".cache/lm-studio/models")
}

fn models_in(ports: Ports, home: &Path, root: &Path) -> Vec<Item> {
    let mut items = Vec::new();
    for publisher in dirs(ports, root) {
        for folder in dirs(ports, &publisher.path) {
            let name = format!("Model {}/{}", publisher.name, folder.name);
            items.push(model(ports, home, Tool::LmStudio, root, folder.path, &name));
        }
    }
    items
}
