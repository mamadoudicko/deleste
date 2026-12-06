//! Ollama: models in `~/.ollama/models`. Measured only. A model is split into
//! pieces shared with other models and listed in an index, so only Ollama's
//! own `ollama rm` removes one cleanly.

use super::{models_and_other, Agent, Found, Live};
use crate::domain::Tool;
use crate::ports::Ports;
use std::path::{Path, PathBuf};

pub struct Ollama;

impl Agent for Ollama {
    fn tool(&self) -> Tool {
        Tool::Ollama
    }

    fn find(&self, _ports: Ports, _home: &Path, _live: &Live) -> Found {
        Found::default()
    }

    fn footprint(
        &self,
        ports: Ports,
        home: &Path,
        _worktrees: &[PathBuf],
    ) -> Vec<(&'static str, u64)> {
        models_and_other(ports, &home.join(".ollama"), "models")
    }
}
