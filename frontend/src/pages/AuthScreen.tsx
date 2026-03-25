import { motion } from "framer-motion";

type AuthScreenProps = {
  token: string;
  pending: boolean;
  error: string;
  onTokenChange: (value: string) => void;
  onSubmit: () => void;
};

export function AuthScreen({
  token,
  pending,
  error,
  onTokenChange,
  onSubmit
}: AuthScreenProps) {
  return (
    <div className="auth-shell">
      <div className="ambient ambient-a" />
      <div className="ambient ambient-b" />
      <div className="ambient ambient-c" />

      <motion.div
        className="auth-card"
        initial={{ opacity: 0, y: 24, scale: 0.98 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ duration: 0.7, ease: [0.22, 1, 0.36, 1] }}
      >
        <div className="eyebrow">limitless access</div>
        <h1>Вход по токену</h1>
        <p className="auth-copy">
          Получите токен в Telegram-боте и вставьте его сюда. После входа
          откроется история чатов и настройки Gemini.
        </p>

        <label className="field">
          <span>Токен доступа</span>
          <input
            autoFocus
            value={token}
            placeholder="lt_xxxxxxxxxxxxxxxxx"
            onChange={(event) => onTokenChange(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                onSubmit();
              }
            }}
          />
        </label>

        {error ? <div className="error-banner">{error}</div> : null}

        <button className="primary-button" disabled={pending} onClick={onSubmit}>
          {pending ? "Проверка..." : "Войти"}
        </button>
      </motion.div>
    </div>
  );
}
