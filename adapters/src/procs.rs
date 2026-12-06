//! Which apps are running.

use deleste_core::ports::Procs;
use std::cell::OnceCell;
use std::path::Path;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Running apps, looked up once per scan.
#[derive(Default)]
pub struct RealProcs {
    system: OnceCell<Option<System>>,
}

impl RealProcs {
    fn system(&self) -> Option<&System> {
        self.system
            .get_or_init(|| {
                let mut system = System::new().ok()?;
                let what = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
                system.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
                Some(system)
            })
            .as_ref()
    }
}

impl RealProcs {
    /// True when a running program matches, or when programs can't be listed.
    fn any_program(&self, matches: impl Fn(&Path) -> bool) -> bool {
        self.system().is_none_or(|system| {
            system
                .processes()
                .values()
                .any(|process| process.exe().is_some_and(&matches))
        })
    }
}

impl Procs for RealProcs {
    /// When the list of apps can't be read, assume Cursor is open.
    fn cursor_running(&self) -> bool {
        self.any_program(|program| program.to_string_lossy().contains("/Cursor.app/Contents/"))
    }

    /// Codex is its app, or a command-line program whose name starts with "codex".
    /// When the list of apps can't be read, assume it is running.
    fn codex_running(&self) -> bool {
        self.any_program(|program| {
            program.to_string_lossy().contains("/Codex.app/Contents/")
                || program
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("codex"))
        })
    }

    /// OpenCode is its app, or a command-line program whose name starts with "opencode".
    /// When the list of apps can't be read, assume it is running.
    fn opencode_running(&self) -> bool {
        self.any_program(|program| {
            program
                .to_string_lossy()
                .contains("/OpenCode.app/Contents/")
                || program
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("opencode"))
        })
    }

    fn pid_alive(&self, pid: u32) -> bool {
        self.system()
            .is_none_or(|s| s.process(Pid::from_u32(pid)).is_some())
    }
}
