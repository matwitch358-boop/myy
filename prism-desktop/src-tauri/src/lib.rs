mod ai;
mod floating_widget;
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
            floating_widget::sphere_drag_finished,
            storage::history::list_conversations,
            storage::history::create_conversation,
            storage::history::get_messages,
            storage::history::delete_conversation,
            storage::history::clear_history,
            ai::send_message,
        ])
        .setup(|app| {
            let handle = app.handle();
            storage::init(handle);

            // Первый запуск релиза: включить автозапуск. Флаг ставится только при успехе,
            // иначе попытка повторится при следующем запуске. В dev-сборке не трогаем реестр.
            let st = handle.state::<storage::Storage>();
            if !cfg!(debug_assertions) && !st.get().autostart_initialized {
                match handle.autolaunch().enable() {
                    Ok(_) => st.update(|s| s.autostart_initialized = true),
                    Err(e) => eprintln!("autostart: не удалось включить: {e}"),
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
