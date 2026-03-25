import { AnimatePresence, motion } from "framer-motion";
import { Plus, Settings2 } from "lucide-react";
import type { ChatSummary } from "../types";

type SidebarProps = {
  open: boolean;
  chats: ChatSummary[];
  activeChatId?: string;
  onClose: () => void;
  onCreateChat: () => void;
  onOpenSettings: () => void;
  onSelectChat: (chatId: string) => void;
};

export function Sidebar({
  open,
  chats,
  activeChatId,
  onClose,
  onCreateChat,
  onOpenSettings,
  onSelectChat
}: SidebarProps) {
  return (
    <AnimatePresence>
      {open ? (
        <>
          <motion.button
            aria-label="Закрыть меню"
            className="sidebar-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onClose}
          />
          <motion.aside
            className="sidebar"
            initial={{ x: -360, opacity: 0 }}
            animate={{ x: 0, opacity: 1 }}
            exit={{ x: -380, opacity: 0 }}
            transition={{ duration: 0.45, ease: [0.22, 1, 0.36, 1] }}
          >
            <div className="sidebar-top">
              <div>
                <div className="sidebar-label">Архив</div>
                <h2>Предыдущие чаты</h2>
              </div>

              <button className="ghost-icon-button" onClick={onCreateChat}>
                <Plus size={18} />
              </button>
            </div>

            <div className="chat-list">
              {chats.length === 0 ? (
                <div className="chat-empty">Пока нет сохраненных диалогов.</div>
              ) : null}

              {chats.map((chat) => (
                <button
                  key={chat.id}
                  className={`chat-list-item ${chat.id === activeChatId ? "active" : ""}`}
                  onClick={() => {
                    onSelectChat(chat.id);
                    onClose();
                  }}
                >
                  <span>{chat.title}</span>
                  <small>{new Date(chat.updatedAt).toLocaleString("ru-RU")}</small>
                </button>
              ))}
            </div>

            <button className="settings-button" onClick={onOpenSettings}>
              <Settings2 size={18} />
              <span>Настройки</span>
            </button>
          </motion.aside>
        </>
      ) : null}
    </AnimatePresence>
  );
}
