use deleste_core::format_bytes;
use deleste_core::watch::Alert;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt as _;

/// Tells the user free space is low. Sent only by the background watch.
pub fn notify(app: &AppHandle, alert: Alert) {
    let body = format!(
        "{} free on this Mac. About {} of AI data is ready for you to review and remove.",
        format_bytes(alert.available),
        format_bytes(alert.recoverable)
    );
    let _ = app
        .notification()
        .builder()
        .title("Free Space Is Low")
        .body(body)
        .show();
}
