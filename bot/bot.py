from __future__ import annotations

import logging
import os
import secrets
import sqlite3
from contextlib import closing
from datetime import datetime, timezone
from pathlib import Path

from dotenv import load_dotenv
from telegram import BotCommand, Update
from telegram.ext import Application, ApplicationBuilder, CommandHandler, ContextTypes


BASE_DIR = Path(__file__).resolve().parent
load_dotenv(BASE_DIR / ".env")

TELEGRAM_BOT_TOKEN = os.getenv("TELEGRAM_BOT_TOKEN", "8605146619:AAHaaOgLqDxUi62VIRMfQCZ13LLE2NGtRMU").strip()
APP_DB_PATH = Path(os.getenv("APP_DB_PATH", "../backend/data/limitless.db")).expanduser()
if not APP_DB_PATH.is_absolute():
    APP_DB_PATH = (BASE_DIR / APP_DB_PATH).resolve()


logging.basicConfig(
    format="%(asctime)s | %(levelname)s | %(name)s | %(message)s",
    level=logging.INFO,
)
LOGGER = logging.getLogger("limitless_token_bot")


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat()


def create_token() -> str:
    return f"lt_{secrets.token_hex(20)}"


def get_connection() -> sqlite3.Connection:
    APP_DB_PATH.parent.mkdir(parents=True, exist_ok=True)
    connection = sqlite3.connect(APP_DB_PATH)
    connection.row_factory = sqlite3.Row
    connection.execute("PRAGMA foreign_keys = ON")
    return connection


def init_schema() -> None:
    with closing(get_connection()) as connection, connection:
        connection.executescript(
            """
            CREATE TABLE IF NOT EXISTS tokens (
                token TEXT PRIMARY KEY,
                telegram_user_id TEXT UNIQUE,
                label TEXT,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                token TEXT PRIMARY KEY,
                gemini_api_key TEXT NOT NULL DEFAULT '',
                model TEXT NOT NULL DEFAULT 'gemini-2.5-flash',
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS chats (
                id TEXT PRIMARY KEY,
                token TEXT NOT NULL,
                title TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            """
        )


def ensure_settings_row(connection: sqlite3.Connection, token: str) -> None:
    connection.execute(
        """
        INSERT OR IGNORE INTO settings (token, gemini_api_key, model, updated_at)
        VALUES (?, '', 'gemini-2.5-flash', ?)
        """,
        (token, utc_now()),
    )


def get_or_create_token(user_id: str, label: str) -> str:
    with closing(get_connection()) as connection, connection:
        existing = connection.execute(
            "SELECT token FROM tokens WHERE telegram_user_id = ?",
            (user_id,),
        ).fetchone()

        if existing:
            token = str(existing["token"])
            ensure_settings_row(connection, token)
            return token

        token = create_token()
        now = utc_now()
        connection.execute(
            """
            INSERT INTO tokens (token, telegram_user_id, label, created_at)
            VALUES (?, ?, ?, ?)
            """,
            (token, user_id, label, now),
        )
        ensure_settings_row(connection, token)
        return token


def rotate_token(user_id: str, label: str) -> str:
    with closing(get_connection()) as connection, connection:
        existing = connection.execute(
            "SELECT token FROM tokens WHERE telegram_user_id = ?",
            (user_id,),
        ).fetchone()

        new_token = create_token()
        now = utc_now()

        if existing:
            old_token = str(existing["token"])
            connection.execute(
                "UPDATE chats SET token = ? WHERE token = ?",
                (new_token, old_token),
            )
            connection.execute(
                "UPDATE settings SET token = ?, updated_at = ? WHERE token = ?",
                (new_token, now, old_token),
            )
            connection.execute(
                """
                UPDATE tokens
                SET token = ?, label = ?, created_at = ?
                WHERE telegram_user_id = ?
                """,
                (new_token, label, now, user_id),
            )
        else:
            connection.execute(
                """
                INSERT INTO tokens (token, telegram_user_id, label, created_at)
                VALUES (?, ?, ?, ?)
                """,
                (new_token, user_id, label, now),
            )

        ensure_settings_row(connection, new_token)
        return new_token


async def start(update: Update, context: ContextTypes.DEFAULT_TYPE) -> None:
    user = update.effective_user
    if user is None or update.effective_chat is None:
        return

    token = get_or_create_token(str(user.id), user.first_name or "Telegram user")
    await update.effective_chat.send_message(
        "Токен доступа для сайта:\n"
        f"{token}\n\n"
        "Откройте сайт и вставьте его в поле входа.\n"
        "Команды:\n"
        "/token — показать текущий токен\n"
        "/reset — перевыпустить токен\n"
        "/help — список команд"
    )


async def token_command(update: Update, context: ContextTypes.DEFAULT_TYPE) -> None:
    user = update.effective_user
    if user is None or update.effective_chat is None:
        return

    token = get_or_create_token(str(user.id), user.first_name or "Telegram user")
    await update.effective_chat.send_message(f"Ваш токен:\n{token}")


async def reset_command(update: Update, context: ContextTypes.DEFAULT_TYPE) -> None:
    user = update.effective_user
    if user is None or update.effective_chat is None:
        return

    token = rotate_token(str(user.id), user.first_name or "Telegram user")
    await update.effective_chat.send_message(f"Новый токен создан:\n{token}")


async def help_command(update: Update, context: ContextTypes.DEFAULT_TYPE) -> None:
    if update.effective_chat is None:
        return

    await update.effective_chat.send_message(
        "/start — получить токен и инструкцию\n"
        "/token — показать текущий токен\n"
        "/reset — перевыпустить токен\n"
        "/help — список команд"
    )


async def post_init(application: Application) -> None:
    await application.bot.set_my_commands(
        [
            BotCommand("start", "получить токен и инструкцию"),
            BotCommand("token", "показать текущий токен"),
            BotCommand("reset", "перевыпустить токен"),
            BotCommand("help", "список команд"),
        ]
    )


def main() -> None:
    if not TELEGRAM_BOT_TOKEN:
        raise RuntimeError("TELEGRAM_BOT_TOKEN is required in bot/.env")

    init_schema()
    application = (
        ApplicationBuilder()
        .token(TELEGRAM_BOT_TOKEN)
        .post_init(post_init)
        .build()
    )

    application.add_handler(CommandHandler("start", start))
    application.add_handler(CommandHandler("token", token_command))
    application.add_handler(CommandHandler("reset", reset_command))
    application.add_handler(CommandHandler("help", help_command))

    LOGGER.info("Bot is running with database %s", APP_DB_PATH)
    application.run_polling(allowed_updates=Update.ALL_TYPES)


if __name__ == "__main__":
    main()
