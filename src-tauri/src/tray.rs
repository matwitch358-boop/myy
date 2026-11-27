use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};
use tauri_plugin_autostart::ManagerExt;

use crate::{floating_widget, storage::Storage};

fn toggle_autostart(app: &AppHandle) -> Result<bool, String> {
    let m = app.autolaunch();
    let on = m.is_enabled().map_err(|e| e.to_string())?;
    let r = if on { m.disable() } else { m.enable() };
    r.map_err(|e| e.to_string())?;
    m.is_enabled().map_err(|e| e.to_string())
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "Показать / скрыть сферу", true, None::<&str>)?;
    let on = app.autolaunch().is_enabled().unwrap_or(false);
    let auto = CheckMenuItem::with_id(app, "autostart", "Запускать с Windows", true, on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&toggle, &auto, &sep, &quit])?;

    let auto_item = auto.clone();
    let mut builder = TrayIconBuilder::new().tooltip("PRISM").menu(&menu);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "toggle" => floating_widget::toggle_sphere(app),
            "autostart" => {
                let state = match toggle_autostart(app) {
                    Ok(v) => v,
                    Err(e) => {
                        app.state::<Storage>().log(&format!("автозапуск: ошибка переключения: {e}"));
                        // Показать реальное состояние, а не ожидаемое.
                        app.autolaunch().is_enabled().unwrap_or(false)
                    }
                };
                let _ = auto_item.set_checked(state);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
