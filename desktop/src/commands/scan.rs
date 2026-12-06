use crate::scanning::{scan_and_show, ScanView};
use tauri::AppHandle;

#[tauri::command(async)]
pub fn scan(app: AppHandle) -> Result<ScanView, String> {
    scan_and_show(&app, false)
}
