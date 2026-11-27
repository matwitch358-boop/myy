mod ai;
mod floating_widget;
mod history;
mod storage;
mod tray;

use tauri::Manager;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .invoke_handler(tauri::generate_handler![
            floating_widget::toggle_chat,
            floating_widget::hide_chat,
            floating_widget::set_sphere_state,
            history::list_conversations,
            history::create_conversation,
            history::get_messages,
            history::add_message,
            history::delete_conversation,
            history::clear_history,
            ai::ask_ai,
        ])
        .setup(|app| {
            let handle = app.handle();
            storage::init(handle)?;
            history::init(handle)?;

            // Первый запуск релизной сборки: включить автозапуск.
            // Флаг ставится только при успехе, иначе попытка повторится.
            let st = handle.state::<storage::Storage>();
            if !cfg!(debug_assertions) && !st.get().autostart_initialized {
                match handle.autolaunch().enable() {
                    Ok(_) => st.update(|s| s.autostart_initialized = true),
                    Err(e) => st.log(&format!("автозапуск: не удалось включить: {e}")),
                }
            }

            floating_widget::setup(handle)?;
            tray::setup(handle)?;
            Ok(())
        })
        .on_window_event(floating_widget::on_window_event)
        .run(tauri::generate_context!())
        .expect("error while running PRISM Desktop");
}
