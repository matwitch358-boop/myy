import { invoke } from "@tauri-apps/api/core";

export interface Conversation { id: number; title: string; updated_at: number }
export interface Message {
  id: number;
  conversation_id: number;
  role: "user" | "assistant";
  content: string;
  created_at: number;
}
export interface SendOutcome { user: Message; assistant: Message | null; error: string | null }

export const api = {
  conversations: () => invoke<Conversation[]>("list_conversations"),
  create: () => invoke<Conversation>("create_conversation"),
  messages: (conversationId: number) => invoke<Message[]>("get_messages", { conversationId }),
  send: (conversationId: number, text: string) =>
    invoke<SendOutcome>("send_message", { conversationId, text }),
  remove: (conversationId: number) => invoke<void>("delete_conversation", { conversationId }),
  clear: () => invoke<void>("clear_history"),
};
