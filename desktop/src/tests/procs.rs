use crate::adapters::RealProcs;
use deleste_core::ports::Procs;

#[test]
fn running_apps_can_be_read() {
    let procs = RealProcs::default();
    assert!(procs.pid_alive(std::process::id()));
    assert!(!procs.pid_alive(u32::MAX - 7));
}
