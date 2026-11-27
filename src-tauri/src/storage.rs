use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sphere_x: Option<i32>,
    pub sphere_y: Option<i32>,
    pub autostart_initialized: bool,
    pub ai_provider: Option<String>,
    pub ai_model: Option<String>,
    pub system_prompt: Option<String>,
}

pub struct Storage {
    path: PathBuf,
    data: Mutex<Settings>,
}

pub fn init(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    fs::create_dir_all(&dir)?;
    let path = dir.join("settings.json");
    let data = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    app.manage(Storage { path, data: Mutex::new(data) });
    Ok(())
}

impl Storage {
    /// Простой лог ошибок в %APPDATA%\app.prism.desktop\prism.log (без секретов).
    pub fn log(&self, msg: &str) {
        use std::io::Write;
        if let Some(dir) = self.path.parent() {
            if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(dir.join("prism.log")) {
                let _ = writeln!(f, "{msg}");
            }
        }
    }

    pub fn get(&self) -> Settings {
        self.data.lock().unwrap().clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut Settings)) {
        let mut d = self.data.lock().unwrap();
        f(&mut d);
        if let Ok(json) = serde_json::to_string_pretty(&*d) {
            let _ = fs::write(&self.path, json);
        }
    }
}
