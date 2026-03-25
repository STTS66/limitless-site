# Limitless Site

Небольшой монорепозиторий с:

- `frontend/` — React + TypeScript интерфейс
- `backend/` — Rust API для токенов, чатов и прокси к Gemini
- `bot/` — отдельный Telegram-бот на Python, который выдает токен доступа

## Что реализовано

- вход только по токену
- хранение истории чатов по токену
- левый сайдбар с предыдущими чатами
- кнопка настроек внизу сайдбара
- настройка Gemini API key и модели
- серверный системный промпт, который не уходит в браузер
- плавные анимации интерфейса

## Быстрый старт

### 1. Frontend

```bash
cd frontend
npm.cmd install
npm.cmd run dev
```

### 2. Backend

```bash
npm.cmd install
cd backend
copy .env.example .env
cargo run
```

Сервер по умолчанию поднимается на `http://127.0.0.1:8787`.

### 3. Telegram Bot

```bash
cd bot
python -m pip install -r requirements.txt
copy .env.example .env
python bot.py
```

После запуска откройте своего бота в Telegram, отправьте `/token` и вставьте полученный токен на сайте.

### Как создать Telegram-бота

1. Откройте `@BotFather` в Telegram.
2. Отправьте `/newbot`.
3. Задайте имя и `username` бота.
4. Скопируйте выданный токен и вставьте его в `bot/.env` как `TELEGRAM_BOT_TOKEN`.

## Где менять скрытый системный промпт

Сервер читает его из переменной `LIMITLESS_SYSTEM_PROMPT` в файле:

- `backend/.env`

Если переменная не задана, используется безопасный промпт по умолчанию из:

- `backend/src/system_prompt.rs`

## Важно

Я не встраивал небезопасный jailbreak-промпт, отключающий ограничения модели или заставляющий ее генерировать вредоносный контент. Но точка конфигурации для обычного server-side системного промпта уже готова и скрыта от клиента.
