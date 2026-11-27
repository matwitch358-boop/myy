use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Window, WindowEvent};

use crate::storage::Storage;

/// Отступы и размер чата в логических px.
const MARGIN: f64 = 8.0;
const GAP: f64 = 8.0;
const CHAT_W: f64 = 380.0;
const CHAT_H: f64 = 520.0;
const STATES: [&str; 5] = ["idle", "listening", "thinking", "speaking", "error"];

static MOVE_GEN: AtomicU64 = AtomicU64::new(0);
/// До этого момента (мс) события Moved считаются программными и не сохраняются.
static IGNORE_MOVES_UNTIL: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// Рабочая область монитора (без панели задач), ближайшего к точке; `primary` — основного.
#[cfg(windows)]
fn work_area(_app: &AppHandle, x: i32, y: i32, primary: bool) -> Option<Rect> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        MONITOR_DEFAULTTOPRIMARY,
    };
    unsafe {
        let flags = if primary { MONITOR_DEFAULTTOPRIMARY } else { MONITOR_DEFAULTTONEAREST };
        let hm = MonitorFromPoint(if primary { POINT { x: 0, y: 0 } } else { POINT { x, y } }, flags);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(hm, &mut mi).as_bool() {
            return None;
        }
        let r = mi.rcWork;
        Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
    }
}

#[cfg(not(windows))]
fn work_area(app: &AppHandle, _x: i32, _y: i32, _primary: bool) -> Option<Rect> {
    let m = app.primary_monitor().ok()??;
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

fn clamp_into(r: Rect, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    (x.clamp(r.left, (r.right - w).max(r.left)), y.clamp(r.top, (r.bottom - h).max(r.top)))
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let sphere = app.get_webview_window("sphere").ok_or("окно sphere не найдено")?;
    let size = sphere.outer_size()?;
    let (w, h) = (size.width as i32, size.height as i32);
    let saved = app.state::<Storage>().get();

    let (x, y) = match (saved.sphere_x, saved.sphere_y) {
        // Сохранённая позиция на существующем мониторе — зажимаем в его рабочую область.
        (Some(x), Some(y)) if on_any_monitor(app, x, y, w, h) => match work_area(app, x + w / 2, y + h / 2, false) {
            Some(r) => clamp_into(r, x, y, w, h),
            None => (x, y),
        },
        // Иначе — правый нижний угол основного монитора над панелью задач.
        _ => {
            let r = work_area(app, 0, 0, true).ok_or("не удалось получить рабочую область")?;
            let m = (MARGIN * sphere.scale_factor()?).round() as i32;
            (r.right - w - m, r.bottom - h - m)
        }
    };
    IGNORE_MOVES_UNTIL.store(now_ms() + 1500, Ordering::SeqCst);
    sphere.set_position(PhysicalPosition::new(x, y))?;
    sphere.set_always_on_top(true)?;
    sphere.show()?;
    Ok(())
}

/// Размещает чат над сферой на том же мониторе; если сверху нет места — под сферой.
fn place_chat(app: &AppHandle) -> Result<(), String> {
    let e = |e: tauri::Error| e.to_string();
    let sphere = app.get_webview_window("sphere").ok_or("нет sphere")?;
    let chat = app.get_webview_window("chat").ok_or("нет chat")?;
    let sp = sphere.outer_position().map_err(e)?;
    let ss = sphere.outer_size().map_err(e)?;
    let sf = sphere.scale_factor().map_err(e)?;
    let (cw, ch) = ((CHAT_W * sf).round() as i32, (CHAT_H * sf).round() as i32);
    let gap = (GAP * sf).round() as i32;

    let mut x = sp.x + ss.width as i32 - cw;
    let mut y = sp.y - ch - gap;
    if let Some(r) = work_area(app, sp.x + ss.width as i32 / 2, sp.y + ss.height as i32 / 2, false) {
        if y < r.top {
            y = sp.y + ss.height as i32 + gap;
        }
        (x, y) = clamp_into(r, x, y, cw, ch);
    }
    // Позиция → размер → позиция: при смене DPI между мониторами размер пересчитывается.
    chat.set_position(PhysicalPosition::new(x, y)).map_err(e)?;
    chat.set_size(PhysicalSize::new(cw as u32, ch as u32)).map_err(e)?;
    chat.set_position(PhysicalPosition::new(x, y)).map_err(e)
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

#[tauri::command]
pub fn set_sphere_state(app: AppHandle, state: String) -> Result<(), String> {
    if !STATES.contains(&state.as_str()) {
        return Err(format!("неизвестное состояние: {state}"));
    }
    app.emit("sphere-state", state).map_err(|e| e.to_string())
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
            api.prevent_close();
            let _ = window.hide();
        }
        WindowEvent::Moved(pos) if window.label() == "sphere" => {
            let app = window.app_handle();
            if app.get_webview_window("chat").and_then(|c| c.is_visible().ok()).unwrap_or(false) {
                let _ = place_chat(app);
            }
            if now_ms() >= IGNORE_MOVES_UNTIL.load(Ordering::SeqCst) {
                schedule_save(app.clone(), *pos);
            }
        }
        _ => {}
    }
}

/// Сохраняет позицию через 400 мс после последнего перемещения.
fn schedule_save(app: AppHandle, pos: PhysicalPosition<i32>) {
    let generation = MOVE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        if MOVE_GEN.load(Ordering::SeqCst) == generation {
            app.state::<Storage>().update(|s| {
                s.sphere_x = Some(pos.x);
                s.sphere_y = Some(pos.y);
            });
        }
    });
}
