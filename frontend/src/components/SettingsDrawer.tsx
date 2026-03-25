import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { X } from "lucide-react";
import type { UserSettings } from "../types";

type SettingsDrawerProps = {
  open: boolean;
  initialSettings: UserSettings | null;
  pending: boolean;
  error: string;
  onClose: () => void;
  onSave: (payload: { geminiApiKey: string; model: string }) => Promise<void>;
  onLogout: () => void;
};

export function SettingsDrawer({
  open,
  initialSettings,
  pending,
  error,
  onClose,
  onSave,
  onLogout
}: SettingsDrawerProps) {
  const [geminiApiKey, setGeminiApiKey] = useState("");
  const [model, setModel] = useState("gemini-2.5-flash");

  useEffect(() => {
    if (!open || !initialSettings) {
      return;
    }

    setGeminiApiKey(initialSettings.geminiApiKey);
    setModel(initialSettings.model);
  }, [initialSettings, open]);

  return (
    <AnimatePresence>
      {open ? (
        <>
          <motion.button
            className="settings-backdrop"
            aria-label="Закрыть настройки"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onClose}
          />

          <motion.section
            className="settings-drawer"
            initial={{ x: 420 }}
            animate={{ x: 0 }}
            exit={{ x: 460 }}
            transition={{ duration: 0.45, ease: [0.22, 1, 0.36, 1] }}
          >
            <div className="settings-head">
              <div>
                <div className="sidebar-label">Gemini</div>
                <h3>Настройки модели</h3>
              </div>

              <button className="ghost-icon-button" onClick={onClose}>
                <X size={18} />
              </button>
            </div>

            <label className="field">
              <span>Gemini API key</span>
              <input
                type="password"
                value={geminiApiKey}
                placeholder="AIza..."
                onChange={(event) => setGeminiApiKey(event.target.value)}
              />
            </label>

            <label className="field">
              <span>Модель</span>
              <input
                value={model}
                placeholder="gemini-2.5-flash"
                onChange={(event) => setModel(event.target.value)}
              />
            </label>

            <div className="settings-note">
              Системный промпт живет на сервере и не отдается клиенту.
            </div>

            {error ? <div className="error-banner">{error}</div> : null}

            <button
              className="primary-button"
              disabled={pending}
              onClick={() => onSave({ geminiApiKey, model })}
            >
              {pending ? "Сохраняю..." : "Сохранить"}
            </button>

            <button className="secondary-button" onClick={onLogout}>
              Выйти из аккаунта
            </button>
          </motion.section>
        </>
      ) : null}
    </AnimatePresence>
  );
}
