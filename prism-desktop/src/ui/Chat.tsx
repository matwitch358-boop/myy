import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, Conversation, Message } from "./api";
import Markdown from "./Markdown";

interface UiMsg { key: string; role: "user" | "assistant" | "error"; content: string }

const toUi = (m: Message): UiMsg => ({ key: `m${m.id}`, role: m.role, content: m.content });
const fmt = (sec: number) =>
  new Date(sec * 1000).toLocaleString("ru-RU", {
    day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit",
  });

export default function Chat() {
  const [view, setView] = useState<"chat" | "history">("chat");
  const [cid, setCid] = useState<number | null>(null);
  const [msgs, setMsgs] = useState<UiMsg[]>([]);
  const [convs, setConvs] = useState<Conversation[]>([]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);
  const endRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  const addError = (e: unknown) =>
    setMsgs((m) => [...m, { key: `e${Date.now()}`, role: "error", content: String(e) }]);

  const refresh = useCallback(async () => {
    try {
      const l = await api.conversations();
      setConvs(l);
      return l;
    } catch (e) {
      addError(e);
      return [];
    }
  }, []);

  const open = useCallback(async (id: number) => {
    try {
      const m = await api.messages(id);
      setCid(id);
      setMsgs(m.map(toUi));
      setView("chat");
    } catch (e) {
      addError(e);
    }
  }, []);

  useEffect(() => {
    (async () => {
      const l = await refresh();
      if (l.length) await open(l[0].id);
    })();
  }, [refresh, open]);

  useEffect(() => endRef.current?.scrollIntoView({ block: "end" }), [msgs, view]);

  useEffect(() => {
    const un = getCurrentWindow().onFocusChanged(({ payload }) => {
      if (payload) inputRef.current?.focus();
    });
    const key = (e: KeyboardEvent) => e.key === "Escape" && invoke("hide_chat");
    window.addEventListener("keydown", key);
    return () => {
      un.then((f) => f());
      window.removeEventListener("keydown", key);
    };
  }, []);

  useEffect(() => {
    const el = inputRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 120)}px`;
  }, [input, view]);

  const send = async () => {
    const text = input.trim();
    if (!text || busy) return;
    setBusy(true);
    setInput("");
    const tmp: UiMsg = { key: `t${Date.now()}`, role: "user", content: text };
    setMsgs((m) => [...m, tmp]);
    try {
      let id = cid;
      if (id === null) {
        id = (await api.create()).id;
        setCid(id);
      }
      const out = await api.send(id, text);
      setMsgs((m) => [
        ...m.filter((x) => x.key !== tmp.key),
        toUi(out.user),
        ...(out.assistant ? [toUi(out.assistant)] : []),
        ...(out.error ? [{ key: `e${Date.now()}`, role: "error" as const, content: out.error }] : []),
      ]);
    } catch (e) {
      addError(e);
    } finally {
      setBusy(false);
      inputRef.current?.focus();
    }
  };

  const newDialog = () => {
    setCid(null);
    setMsgs([]);
    setView("chat");
    setTimeout(() => inputRef.current?.focus(), 0);
  };

  const showHistory = () => {
    setConfirmClear(false);
    setView("history");
    void refresh();
  };

  const removeConv = async (id: number) => {
    try {
      await api.remove(id);
      if (id === cid) newDialog(), setView("history");
      await refresh();
    } catch (e) {
      addError(e);
    }
  };

  const clearAll = async () => {
    if (!confirmClear) return setConfirmClear(true);
    try {
      await api.clear();
      setConfirmClear(false);
      setCid(null);
      setMsgs([]);
      await refresh();
    } catch (e) {
      addError(e);
    }
  };

  return (
    <div className="panel">
      <header className="panel-head" data-tauri-drag-region>
        <span data-tauri-drag-region>PRISM</span>
        <div className="head-actions">
          <button className="txt-btn" onClick={newDialog}>Новый диалог</button>
          <button className="txt-btn" onClick={view === "chat" ? showHistory : () => setView("chat")}>
            {view === "chat" ? "История" : "Назад"}
          </button>
          <button className="panel-close" onClick={() => invoke("hide_chat")} aria-label="Закрыть">×</button>
        </div>
      </header>

      {view === "history" ? (
        <main className="panel-body">
          <ul className="conv-list">
            {convs.length === 0 && <li className="empty">История пуста.</li>}
            {convs.map((c) => (
              <li key={c.id} className={c.id === cid ? "active" : ""}>
                <button className="conv" onClick={() => open(c.id)}>
                  <span className="conv-title">{c.title || "Без названия"}</span>
                  <time>{fmt(c.updated_at)}</time>
                </button>
                <button className="panel-close" aria-label="Удалить диалог" onClick={() => removeConv(c.id)}>×</button>
              </li>
            ))}
          </ul>
          {convs.length > 0 && (
            <button className={`clear-btn${confirmClear ? " danger" : ""}`} onClick={clearAll}>
              {confirmClear ? "Нажмите ещё раз: удалить всю историю" : "Очистить историю"}
            </button>
          )}
        </main>
      ) : (
        <>
          <main className="panel-body messages">
            {msgs.length === 0 && <p className="empty">Напишите сообщение, чтобы начать диалог.</p>}
            {msgs.map((m) => (
              <div key={m.key} className={`msg ${m.role}`}>
                {m.role === "assistant" ? <Markdown text={m.content} /> : <div className="plain">{m.content}</div>}
              </div>
            ))}
            {busy && <div className="msg assistant typing">PRISM думает…</div>}
            <div ref={endRef} />
          </main>
          <div className="composer">
            <textarea
              ref={inputRef}
              rows={1}
              value={input}
              placeholder="Сообщение (Enter — отправить, Shift+Enter — новая строка)"
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                  e.preventDefault();
                  void send();
                }
              }}
            />
            <button className="send" onClick={send} disabled={busy || !input.trim()}>Отправить</button>
          </div>
        </>
      )}
    </div>
  );
}
