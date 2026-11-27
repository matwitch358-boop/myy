//! Точка подключения ИИ. Провайдеры добавляются в `complete`.
//! Ответы не имитируются: без настроенного провайдера возвращается ошибка.

use tauri::{AppHandle, Manager, State};

use crate::history::{self, Db, Message};
use crate::storage::Storage;

/// Запрос к провайдеру: полная история диалога → текст ответа.
fn complete(provider: &str, _model: &str, _system_prompt: &str, _history: &[Message]) -> Result<String, String> {
    Err(format!("Провайдер «{provider}» пока не поддерживается."))
}

#[tauri::command]
pub async fn ask_ai(app: AppHandle, db: State<'_, Db>, conversation_id: i64) -> Result<Message, String> {
    let s = app.state::<Storage>().get();
    let provider = s
        .ai_provider
        .filter(|p| !p.is_empty())
        .ok_or("ИИ не настроен: нужно выбрать провайдера и указать ключ API (настройки появятся на следующем этапе).")?;
    let msgs = history::messages_of(&db, conversation_id)?;
    let reply = complete(
        &provider,
        s.ai_model.as_deref().unwrap_or(""),
        s.system_prompt.as_deref().unwrap_or(""),
        &msgs,
    )?;
    history::insert(&db, conversation_id, "assistant", &reply)
}
