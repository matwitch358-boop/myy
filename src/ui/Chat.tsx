import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api, type ChatMessage, type Conversation, type SphereState } from "../api";
import Message from "./Message";

const sphere = (s: SphereState) => api.setSphereState(s).catch(() => {});

export default function Chat() {
  const [convs, setConvs] = useState<Conversation[]>([]);
  const [current, setCurrent] = useState<number | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [showList, setShowList] = useState(false);
  const [confirm, setConfirm] = useState<number | "all" | null>(null);
  const endRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  const refresh = useCallback(async () => {
    const l = await api.listConversations();
    setConvs(l);
    return l;
  }, []);

  useEffect(() => {
    (async () => {
      try {
        const l = await refresh();
        if (l.length) {
          setCurrent(l[0].id);
          setMessages(await api.getMessages(l[0].id));
        }
      } catch (e) {
        setError(String(e));
      }
    })();
  }, [refresh]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ block: "end" });
  }, [messages, busy]);

  const open = async (id: number) => {
    try {
      setMessages(await api.getMessages(id));
      setCurrent(id);
      setShowList(false);
      setError(null);
      setConfirm(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const newChat = () => {
    setCurrent(null);
    setMessages([]);
    setError(null);
    setShowList(false);
    setConfirm(null);
    inputRef.current?.focus();
  };

  const send = async () => {
    const text = input.trim();
    if (!text || busy) return;
    setBusy(true);
    setError(null);
    setInput("");
    let saved = false;
    try {
      let id = current;
      if (id === null) {
        id = (await api.createConversation()).id; // диалог создаётся при первом сообщении
        setCurrent(id);
      }
      const m = await api.addMessage(id, "user", text);
      saved = true;
      setMessages((p) => [...p, m]);
      sphere("thinking");
      const reply = await api.askAi(id);
      setMessages((p) => [...p, reply]);
      sphere("idle");
    } catch (e) {
      if (!saved) setInput(text);
      setError(String(e));
      sphere("error");
      setTimeout(() => sphere("idle"), 3000);
    } finally {
      setBusy(false);
      refresh().catch(() => {});
    }
  };

  const remove = async (id: number | "all") => {
    if (confirm !== id) return setConfirm(id); // подтверждение вторым нажатием
    try {
      if (id === "all") await api.clearHistory();
      else await api.deleteConversation(id);
      const l = await refresh();
      if (id === "all" || id === current) newChat();
      else setConvs(l);
      setConfirm(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const title = convs.find((c) => c.id === current)?.title ?? "Новый диалог";
  const rows = Math.min(5, Math.max(1, input.split("\n").length));

  return (
    <div className="panel">
      <header className="panel-head" data-tauri-drag-region>
        <span className="panel-title" data-tauri-drag-region>{title}</span>
        <div className="panel-actions">
          <button className="icon-btn" onClick={() => setShowList((v) => !v)} aria-label="История" title="История">☰</button>
          <button className="icon-btn" onClick={newChat} aria-label="Новый диалог" title="Новый диалог">+</button>
          <button className="icon-btn" onClick={() => invoke("hide_chat")} aria-label="Закрыть" title="Закрыть">×</button>
        </div>
      </header>

      {showList ? (
        <main className="panel-body list">
          {convs.length === 0 && <p className="empty">История пуста.</p>}
          {convs.map((c) => (
            <div key={c.id} className={`conv ${c.id === current ? "active" : ""}`}>
              <button className="conv-open" onClick={() => open(c.id)}>
                <span className="conv-title">{c.title}</span>
                <span className="conv-date">{new Date(c.updatedAt).toLocaleDateString("ru-RU")}</span>
              </button>
              <button className="text-btn danger" onClick={() => remove(c.id)}>
                {confirm === c.id ? "Удалить?" : "Удалить"}
              </button>
            </div>
          ))}
          {convs.length > 0 && (
            <button className="text-btn danger wide" onClick={() => remove("all")}>
              {confirm === "all" ? "Точно очистить всю историю?" : "Очистить всю историю"}
            </button>
          )}
        </main>
      ) : (
        <main className="panel-body">
          {messages.length === 0 && <p className="empty">Напишите сообщение, чтобы начать диалог.</p>}
          {messages.map((m) => (
            <Message key={m.id} role={m.role} content={m.content} />
          ))}
          {busy && <div className="typing">PRISM думает…</div>}
          <div ref={endRef} />
        </main>
      )}

      {error && <div className="error" role="alert">{error}</div>}

      <footer className="composer">
        <textarea
          ref={inputRef}
          rows={rows}
          value={input}
          placeholder="Сообщение"
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              send();
            }
          }}
        />
        <button className="send" onClick={send} disabled={busy || !input.trim()}>Отправить</button>
      </footer>
    </div>
  );
}
