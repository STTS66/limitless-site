import { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { LoaderCircle, Sparkles } from "lucide-react";
import { api } from "./api";
import { Sidebar } from "./components/Sidebar";
import { SettingsDrawer } from "./components/SettingsDrawer";
import { AuthScreen } from "./pages/AuthScreen";
import type { BootstrapResponse, ChatDetail, ChatSummary, UserSettings } from "./types";

const TOKEN_STORAGE_KEY = "limitless_access_token";

function summaryFromChat(chat: ChatDetail): ChatSummary {
  return {
    id: chat.id,
    title: chat.title,
    createdAt: chat.createdAt,
    updatedAt: chat.updatedAt
  };
}

function sortChats(chats: ChatSummary[]) {
  return [...chats].sort(
    (left, right) =>
      new Date(right.updatedAt).getTime() - new Date(left.updatedAt).getTime()
  );
}

export default function App() {
  const [tokenInput, setTokenInput] = useState("");
  const [accessToken, setAccessToken] = useState<string | null>(() =>
    localStorage.getItem(TOKEN_STORAGE_KEY)
  );
  const [authPending, setAuthPending] = useState(false);
  const [authError, setAuthError] = useState("");

  const [loadingApp, setLoadingApp] = useState(Boolean(accessToken));
  const [appError, setAppError] = useState("");
  const [sidebarOpen, setSidebarOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsSaving, setSettingsSaving] = useState(false);
  const [settingsError, setSettingsError] = useState("");

  const [chats, setChats] = useState<ChatSummary[]>([]);
  const [activeChat, setActiveChat] = useState<ChatDetail | null>(null);
  const [settings, setSettings] = useState<UserSettings | null>(null);
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);

  const messagesRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!messagesRef.current) {
      return;
    }

    messagesRef.current.scrollTo({
      top: messagesRef.current.scrollHeight,
      behavior: "smooth"
    });
  }, [activeChat?.messages.length, sending]);

  useEffect(() => {
    if (!accessToken) {
      return;
    }

    void bootstrap(accessToken);
  }, [accessToken]);

  async function bootstrap(token: string) {
    setLoadingApp(true);
    setAppError("");

    try {
      const data = await api.bootstrap(token);
      await hydrateFromBootstrap(token, data);
    } catch (error) {
      const message =
        error instanceof Error ? error.message : "Не удалось загрузить данные.";
      setAppError(message);
      handleLogout();
    } finally {
      setLoadingApp(false);
    }
  }

  async function hydrateFromBootstrap(token: string, data: BootstrapResponse) {
    setChats(sortChats(data.chats));
    setSettings(data.settings);

    if (data.activeChat) {
      setActiveChat(data.activeChat);
      return;
    }

    const created = await api.createChat(token);
    setActiveChat(created.chat);
    setChats([summaryFromChat(created.chat)]);
  }

  async function handleLogin() {
    const token = tokenInput.trim();
    if (!token) {
      setAuthError("Введите токен.");
      return;
    }

    setAuthPending(true);
    setAuthError("");

    try {
      await api.validateToken(token);
      localStorage.setItem(TOKEN_STORAGE_KEY, token);
      setAccessToken(token);
      setTokenInput("");
    } catch (error) {
      setAuthError(error instanceof Error ? error.message : "Вход не удался.");
    } finally {
      setAuthPending(false);
    }
  }

  function handleLogout() {
    localStorage.removeItem(TOKEN_STORAGE_KEY);
    setAccessToken(null);
    setChats([]);
    setActiveChat(null);
    setSettings(null);
    setSidebarOpen(false);
    setSettingsOpen(false);
    setDraft("");
  }

  async function handleCreateChat() {
    if (!accessToken) {
      return;
    }

    try {
      const { chat } = await api.createChat(accessToken);
      setActiveChat(chat);
      setChats((current) => sortChats([summaryFromChat(chat), ...current]));
      setSidebarOpen(false);
    } catch (error) {
      setAppError(error instanceof Error ? error.message : "Не удалось создать чат.");
    }
  }

  async function handleSelectChat(chatId: string) {
    if (!accessToken) {
      return;
    }

    try {
      const { chat } = await api.getChat(accessToken, chatId);
      setActiveChat(chat);
      setAppError("");
    } catch (error) {
      setAppError(error instanceof Error ? error.message : "Не удалось открыть чат.");
    }
  }

  async function handleSaveSettings(payload: {
    geminiApiKey: string;
    model: string;
  }) {
    if (!accessToken) {
      return;
    }

    setSettingsSaving(true);
    setSettingsError("");

    try {
      const nextSettings = await api.updateSettings(accessToken, payload);
      setSettings(nextSettings);
      setSettingsOpen(false);
    } catch (error) {
      setSettingsError(
        error instanceof Error ? error.message : "Не удалось сохранить настройки."
      );
    } finally {
      setSettingsSaving(false);
    }
  }

  async function handleSendMessage() {
    if (!accessToken || !activeChat || sending) {
      return;
    }

    const message = draft.trim();
    if (!message) {
      return;
    }

    setSending(true);
    setAppError("");
    setDraft("");

    try {
      const { chat } = await api.sendMessage(accessToken, activeChat.id, message);
      setActiveChat(chat);
      setChats((current) =>
        sortChats([summaryFromChat(chat), ...current.filter((item) => item.id !== chat.id)])
      );
    } catch (error) {
      setAppError(error instanceof Error ? error.message : "Сообщение не отправлено.");
      setDraft(message);
    } finally {
      setSending(false);
    }
  }

  const greeting = useMemo(() => {
    if (!settings?.configured) {
      return "Добавьте Gemini API key в настройках, чтобы запустить чат.";
    }

    return `Активная модель: ${settings.model}`;
  }, [settings]);

  if (!accessToken) {
    return (
      <AuthScreen
        token={tokenInput}
        pending={authPending}
        error={authError}
        onTokenChange={setTokenInput}
        onSubmit={handleLogin}
      />
    );
  }

  return (
    <div className="app-shell">
      <div className="ambient ambient-a" />
      <div className="ambient ambient-b" />
      <div className="ambient ambient-c" />

      <button
        className="menu-button"
        aria-label="Открыть меню"
        onClick={() => setSidebarOpen(true)}
      >
        <span />
        <span />
        <span />
      </button>

      <Sidebar
        open={sidebarOpen}
        chats={chats}
        activeChatId={activeChat?.id}
        onClose={() => setSidebarOpen(false)}
        onCreateChat={handleCreateChat}
        onOpenSettings={() => {
          setSidebarOpen(false);
          setSettingsOpen(true);
        }}
        onSelectChat={handleSelectChat}
      />

      <SettingsDrawer
        open={settingsOpen}
        initialSettings={settings}
        pending={settingsSaving}
        error={settingsError}
        onClose={() => {
          setSettingsOpen(false);
          setSettingsError("");
        }}
        onSave={handleSaveSettings}
        onLogout={handleLogout}
      />

      <main className="chat-shell">
        <motion.section
          className="chat-panel"
          initial={{ opacity: 0, y: 24 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.6, ease: [0.22, 1, 0.36, 1] }}
        >
          <header className="chat-header">
            <div>
              <div className="eyebrow">limitless</div>
              <h1>{activeChat?.title ?? "Новый чат"}</h1>
            </div>

            <div className={`status-pill ${settings?.configured ? "ready" : "warning"}`}>
              <Sparkles size={14} />
              <span>{greeting}</span>
            </div>
          </header>

          {loadingApp ? (
            <div className="center-state">
              <LoaderCircle className="spin" size={28} />
              <span>Загружаю диалог...</span>
            </div>
          ) : (
            <>
              <div className="messages" ref={messagesRef}>
                {activeChat?.messages.length ? (
                  <AnimatePresence initial={false}>
                    {activeChat.messages.map((message) => (
                      <motion.article
                        key={message.id}
                        className={`message-bubble ${message.role === "user" ? "user" : "model"}`}
                        initial={{ opacity: 0, y: 18 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -12 }}
                        transition={{ duration: 0.35 }}
                      >
                        <div className="message-role">
                          {message.role === "user" ? "Вы" : "Gemini"}
                        </div>
                        <p>{message.content}</p>
                      </motion.article>
                    ))}
                  </AnimatePresence>
                ) : (
                  <div className="empty-chat">
                    <h2>Готов к диалогу</h2>
                    <p>Откройте настройки, укажите Gemini API key и начинайте чат.</p>
                  </div>
                )}

                {sending ? (
                  <motion.div
                    className="typing-indicator"
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0 }}
                  >
                    <span />
                    <span />
                    <span />
                  </motion.div>
                ) : null}
              </div>

              <div className="composer-shell">
                {appError ? <div className="error-banner">{appError}</div> : null}
                <div className="composer">
                  <textarea
                    rows={1}
                    value={draft}
                    placeholder="Напишите сообщение Gemini..."
                    onChange={(event) => setDraft(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter" && !event.shiftKey) {
                        event.preventDefault();
                        void handleSendMessage();
                      }
                    }}
                  />

                  <button className="primary-button send-button" onClick={handleSendMessage}>
                    {sending ? "..." : "Отправить"}
                  </button>
                </div>
              </div>
            </>
          )}
        </motion.section>
      </main>
    </div>
  );
}
