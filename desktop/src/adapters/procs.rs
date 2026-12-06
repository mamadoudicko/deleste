//! Which apps are running.

use deleste_core::ports::Procs;
use std::cell::OnceCell;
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

impl Procs for RealProcs {
    /// When the list of apps can't be read, assume Cursor is open.
    fn cursor_running(&self) -> bool {
        self.system().is_none_or(|s| {
            s.processes().values().any(|p| {
                p.exe()
                    .is_some_and(|exe| exe.to_string_lossy().contains("/Cursor.app/Contents/"))
            })
        })
    }

    fn pid_alive(&self, pid: u32) -> bool {
        self.system()
            .is_none_or(|s| s.process(Pid::from_u32(pid)).is_some())
    }
}
