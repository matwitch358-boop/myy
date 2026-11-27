//! Подключение ИИ. Сейчас провайдеры не реализованы: `complete` честно
//! возвращает `NotConfigured` (ответы не имитируются). Этап 6 добавит
//! провайдеров, модель, системный промпт и безопасное хранение ключа.

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::floating_widget;
use crate::storage::history::{History, Message};

/// Сколько последних сообщений диалога уходит ИИ как контекст.
const CONTEXT_LIMIT: usize = 40;

#[derive(Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug)]
pub enum AiError {
    NotConfigured,
}

impl std::fmt::Display for AiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AiError::NotConfigured => {
                write!(f, "ИИ не подключён: провайдер, модель и API-ключ ещё не настроены.")
            }
        }
    }
}

/// Единая точка вызова ИИ: контекст диалога -> текст ответа.
pub async fn complete(_app: &AppHandle, _context: Vec<ChatMessage>) -> Result<String, AiError> {
    Err(AiError::NotConfigured)
}

#[derive(Serialize)]
pub struct SendOutcome {
    user: Message,
    assistant: Option<Message>,
    error: Option<String>,
}

#[tauri::command]
pub async fn send_message(
    app: AppHandle,
    conversation_id: i64,
    text: String,
) -> Result<SendOutcome, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Пустое сообщение".into());
    }

    let (user, context) = {
        let h = app.state::<History>();
        let user = h.add(conversation_id, "user", &text).map_err(|e| e.to_string())?;
        let all = h.messages(conversation_id).map_err(|e| e.to_string())?;
        let start = all.len().saturating_sub(CONTEXT_LIMIT);
        let ctx = all[start..]
            .iter()
            .map(|m| ChatMessage { role: m.role.clone(), content: m.content.clone() })
            .collect::<Vec<_>>();
        (user, ctx)
    };

    floating_widget::emit_state(&app, "thinking");
    match complete(&app, context).await {
        Ok(reply) => {
            let a = app
                .state::<History>()
                .add(conversation_id, "assistant", &reply)
                .map_err(|e| e.to_string())?;
            floating_widget::emit_state(&app, "idle");
            Ok(SendOutcome { user, assistant: Some(a), error: None })
        }
        Err(err) => {
            floating_widget::flash_error(&app);
            Ok(SendOutcome { user, assistant: None, error: Some(err.to_string()) })
        }
    }
}
