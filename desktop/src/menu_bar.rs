//! The menu bar icon and its menu.

use crate::state::{lock, AppState};
use crate::window::show_window;
use deleste_core::format_bytes;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Wry};

const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");
const TRAY_ICON_LOW: &[u8] = include_bytes!("../icons/tray-low.png");

/// The two lines of the menu that change after each scan.
pub struct MenuBar {
    footprint: MenuItem<Wry>,
    recoverable: MenuItem<Wry>,
}

pub fn build_menu_bar(app: &AppHandle) -> tauri::Result<MenuBar> {
    let footprint = MenuItem::with_id(
        app,
        "footprint",
        "AI footprint: looking…",
        false,
        None::<&str>,
    )?;
    let recoverable = MenuItem::with_id(app, "recoverable", " ", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Deleste", true, None::<&str>)?;
    let rescan = MenuItem::with_id(app, "rescan", "Scan Now", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Deleste", true, Some("Cmd+Q"))?;
    let menu = Menu::with_items(
        app,
        &[
            &footprint,
            &recoverable,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &rescan,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    TrayIconBuilder::with_id("main")
        .icon_templated(Image::from_bytes(TRAY_ICON)?)
        .tooltip("Deleste")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "rescan" => {
                show_window(app);
                let _ = app.emit("rescan", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(MenuBar {
        footprint,
        recoverable,
    })
}

/// Shows the latest scan in the menu and on the icon.
pub fn show_in_menu_bar(app: &AppHandle, total: u64, summary: &str, low: bool) {
    let state = app.state::<AppState>();
    if let Some(menu) = lock(&state.menu_bar).as_ref() {
        let _ = menu
            .footprint
            .set_text(format!("AI footprint: {}", format_bytes(total)));
        let _ = menu.recoverable.set_text(summary);
    }
    // The icon fills in when free space is low. Shape, not colour, carries the state.
    if let (Some(tray), Ok(icon)) = (
        app.tray_by_id("main"),
        Image::from_bytes(if low { TRAY_ICON_LOW } else { TRAY_ICON }),
    ) {
        let _ = tray.set_icon_templated(Some(icon));
    }
}
