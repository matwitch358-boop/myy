use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Window, WindowEvent};

use crate::storage::Storage;

/// Отступы (логические px) и размер чата — должен совпадать с tauri.conf.json.
const MARGIN: f64 = 8.0;
const GAP: f64 = 8.0;
const CHAT_W: f64 = 380.0;
const CHAT_H: f64 = 520.0;
const STATES: [&str; 5] = ["idle", "listening", "thinking", "speaking", "error"];

static STATE_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// Рабочая область (без панели задач) монитора, на котором лежит точка.
/// `primary = true` — основной монитор.
#[cfg(windows)]
fn work_area_at(_app: &AppHandle, x: i32, y: i32, primary: bool) -> Option<Rect> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        MONITOR_DEFAULTTOPRIMARY,
    };
    let flag = if primary { MONITOR_DEFAULTTOPRIMARY } else { MONITOR_DEFAULTTONEAREST };
    unsafe {
        let hm = MonitorFromPoint(POINT { x, y }, flag);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hm, &mut mi).as_bool() {
            return None;
        }
        let r = mi.rcWork;
        Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
    }
}

#[cfg(not(windows))]
fn work_area_at(app: &AppHandle, x: i32, y: i32, primary: bool) -> Option<Rect> {
    let mons = app.available_monitors().ok()?;
    let hit = mons.into_iter().find(|m| {
        let (p, s) = (m.position(), m.size());
        x >= p.x && x < p.x + s.width as i32 && y >= p.y && y < p.y + s.height as i32
    });
    let m = if primary { app.primary_monitor().ok()? } else { hit.or(app.primary_monitor().ok()?) }?;
    let (p, s) = (m.position(), m.size());
    Some(Rect { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 })
}

fn on_any_monitor(app: &AppHandle, x: i32, y: i32, w: i32, h: i32) -> bool {
    let (cx, cy) = (x + w / 2, y + h / 2);
    app.available_monitors().unwrap_or_default().iter().any(|m| {
        let (p, s) = (m.position(), m.size());
        cx >= p.x && cx < p.x + s.width as i32 && cy >= p.y && cy < p.y + s.height as i32
    })
}

fn clamp_in(r: Rect, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    (x.clamp(r.left, (r.right - w).max(r.left)), y.clamp(r.top, (r.bottom - h).max(r.top)))
}

/// Возвращает сферу в рабочую область её монитора (не под панель задач).
fn fit_sphere(app: &AppHandle) {
    let Some(s) = app.get_webview_window("sphere") else { return };
    let (Ok(p), Ok(sz)) = (s.outer_position(), s.outer_size()) else { return };
    let (w, h) = (sz.width as i32, sz.height as i32);
    if let Some(r) = work_area_at(app, p.x + w / 2, p.y + h / 2, false) {
        let (x, y) = clamp_in(r, p.x, p.y, w, h);
        if (x, y) != (p.x, p.y) {
            let _ = s.set_position(PhysicalPosition::new(x, y));
        }
    }
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let sphere = app.get_webview_window("sphere").ok_or("окно sphere не найдено")?;
    let size = sphere.outer_size()?;
    let (w, h) = (size.width as i32, size.height as i32);
    let saved = app.state::<Storage>().get();

    let pos = match (saved.sphere_x, saved.sphere_y) {
        (Some(x), Some(y)) if on_any_monitor(app, x, y, w, h) => PhysicalPosition::new(x, y),
        _ => {
            let r = work_area_at(app, 0, 0, true).ok_or("не удалось получить рабочую область")?;
            let m = (MARGIN * sphere.scale_factor()?) as i32;
            PhysicalPosition::new(r.right - w - m, r.bottom - h - m)
        }
    };
    sphere.set_position(pos)?;
    sphere.set_always_on_top(true)?;
    sphere.show()?;
    // Размер мог измениться при смене DPI на другом мониторе.
    fit_sphere(app);
    Ok(())
}

/// Чат над сферой, по её правому краю, в рабочей области монитора сферы.
fn place_chat(app: &AppHandle) -> Result<(), String> {
    let sphere = app.get_webview_window("sphere").ok_or("нет sphere")?;
    let chat = app.get_webview_window("chat").ok_or("нет chat")?;
    let sp = sphere.outer_position().map_err(|e| e.to_string())?;
    let ss = sphere.outer_size().map_err(|e| e.to_string())?;
    let sf = sphere.scale_factor().map_err(|e| e.to_string())?;
    let (cw, ch) = ((CHAT_W * sf) as i32, (CHAT_H * sf) as i32);
    let gap = (GAP * sf) as i32;
    let (sw, sh) = (ss.width as i32, ss.height as i32);

    let mut x = sp.x + sw - cw;
    let mut y = sp.y - ch - gap;
    if let Some(r) = work_area_at(app, sp.x + sw / 2, sp.y + sh / 2, false) {
        if y < r.top {
            y = sp.y + sh + gap; // сверху нет места — под сферой
        }
        (x, y) = clamp_in(r, x, y, cw, ch);
    }
    chat.set_position(PhysicalPosition::new(x, y)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_chat(app: AppHandle) -> Result<bool, String> {
    let chat = app.get_webview_window("chat").ok_or("нет chat")?;
    if chat.is_visible().map_err(|e| e.to_string())? {
        chat.hide().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        place_chat(&app)?;
        chat.show().map_err(|e| e.to_string())?;
        chat.set_focus().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
pub fn hide_chat(app: AppHandle) {
    if let Some(c) = app.get_webview_window("chat") {
        let _ = c.hide();
    }
}

/// Отправляет состояние сферы; новое состояние отменяет отложенный сброс ошибки.
pub fn emit_state(app: &AppHandle, state: &str) {
    STATE_GEN.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit("sphere-state", state);
}

/// Показывает «ошибку» 2,5 с и возвращает «ожидание», если состояние не менялось.
pub fn flash_error(app: &AppHandle) {
    emit_state(app, "error");
    let generation = STATE_GEN.load(Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2500));
        if STATE_GEN.load(Ordering::SeqCst) == generation {
            let _ = app.emit("sphere-state", "idle");
        }
    });
}

#[tauri::command]
pub fn set_sphere_state(app: AppHandle, state: String) -> Result<(), String> {
    if !STATES.contains(&state.as_str()) {
        return Err(format!("неизвестное состояние: {state}"));
    }
    emit_state(&app, &state);
    Ok(())
}

/// Вызывается фронтендом после завершения перетаскивания (в т.ч. неудачного):
/// возвращает сферу в рабочую область и сохраняет позицию.
#[tauri::command]
pub fn sphere_drag_finished(app: AppHandle) {
    fit_sphere(&app);
    if let Some(s) = app.get_webview_window("sphere") {
        if let Ok(p) = s.outer_position() {
            app.state::<Storage>().update(|st| {
                st.sphere_x = Some(p.x);
                st.sphere_y = Some(p.y);
            });
        }
    }
}

/// Показать/скрыть сферу (из трея).
pub fn toggle_sphere(app: &AppHandle) {
    if let Some(s) = app.get_webview_window("sphere") {
        if s.is_visible().unwrap_or(false) {
            let _ = s.hide();
            hide_chat(app.clone());
        } else {
            let _ = s.show();
        }
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close(); // выход только через трей
            let _ = window.hide();
        }
        WindowEvent::Moved(_) if window.label() == "sphere" => {
            let app = window.app_handle();
            let chat_open = app
                .get_webview_window("chat")
                .and_then(|c| c.is_visible().ok())
                .unwrap_or(false);
            if chat_open {
                let _ = place_chat(app);
            }
        }
        _ => {}
    }
}
