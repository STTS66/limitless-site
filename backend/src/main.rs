mod db;
mod gemini;
mod models;
mod system_prompt;

use std::{env, net::SocketAddr, sync::Arc};

use anyhow::Context;
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use models::{
    AuthRequest, AuthResponse, BootstrapResponse, ChatEnvelope, CreateChatRequest, ErrorResponse,
    SendMessageRequest, UpdateSettingsRequest, UserSettings,
};
use reqwest::Client;
use rusqlite::Connection;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Clone)]
struct AppState {
    db_path: Arc<String>,
    system_prompt: Arc<String>,
    client: Client,
}

type ApiResult<T> = Result<Json<T>, ApiError>;

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let payload = Json(ErrorResponse {
            error: self.message,
        });

        (self.status, payload).into_response()
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "limitless_backend=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("PORT").unwrap_or_else(|_| "8787".to_string());
    let db_path = env::var("DB_PATH").unwrap_or_else(|_| "./data/limitless.db".to_string());
    let system_prompt = env::var("LIMITLESS_SYSTEM_PROMPT")
        .unwrap_or_else(|_| system_prompt::DEFAULT_SYSTEM_PROMPT.to_string());

    with_db(db_path.clone(), |conn| db::init_schema(&conn))
        .await
        .context("failed to initialize database")?;

    let state = AppState {
        db_path: Arc::new(db_path),
        system_prompt: Arc::new(system_prompt),
        client: Client::builder()
            .use_rustls_tls()
            .build()
            .context("failed to create HTTP client")?,
    };

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/validate", post(validate_token))
        .route("/api/bootstrap", get(bootstrap))
        .route("/api/chats", get(list_chats).post(create_chat))
        .route("/api/chats/:id", get(get_chat))
        .route("/api/chats/:id/messages", post(send_message))
        .route("/api/settings", get(get_settings).put(update_settings))
        .with_state(state)
        .layer(
            CorsLayer::new()
                .allow_origin("http://localhost:5173".parse().unwrap())
                .allow_methods([
                    axum::http::Method::GET,
                    axum::http::Method::POST,
                    axum::http::Method::PUT,
                ])
                .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]),
        )
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .context("invalid HOST/PORT combination")?;

    tracing::info!("server listening on http://{addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn health() -> &'static str {
    "ok"
}

async fn validate_token(
    State(state): State<AppState>,
    Json(payload): Json<AuthRequest>,
) -> ApiResult<AuthResponse> {
    let token = payload.token.trim().to_string();
    if token.is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "Введите токен доступа.",
        ));
    }

    let exists = with_db((*state.db_path).clone(), move |conn| db::token_exists(&conn, &token))
        .await
        .map_err(internal_error)?;

    if !exists {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Токен не найден. Получите его у Telegram-бота.",
        ));
    }

    Ok(Json(AuthResponse { ok: true }))
}

async fn bootstrap(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<BootstrapResponse> {
    let token = bearer_token(&headers)?;
    let db_path = (*state.db_path).clone();

    let bootstrap = with_db(db_path, move |conn| {
        db::ensure_token_exists(&conn, &token)?;
        let chats = db::list_chats(&conn, &token)?;
        let active_chat = if let Some(first_chat) = chats.first() {
            Some(db::get_chat_detail(&conn, &token, &first_chat.id)?)
        } else {
            None
        };

        Ok(BootstrapResponse {
            settings: db::get_settings(&conn, &token)?,
            chats,
            active_chat,
        })
    })
    .await
    .map_err(map_domain_error)?;

    Ok(Json(bootstrap))
}

async fn list_chats(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Vec<models::ChatSummary>> {
    let token = bearer_token(&headers)?;
    let chats = with_db((*state.db_path).clone(), move |conn| {
        db::ensure_token_exists(&conn, &token)?;
        db::list_chats(&conn, &token)
    })
    .await
    .map_err(map_domain_error)?;

    Ok(Json(chats))
}

async fn create_chat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreateChatRequest>,
) -> ApiResult<ChatEnvelope> {
    let token = bearer_token(&headers)?;
    let title = payload.title.unwrap_or_default();
    let chat = with_db((*state.db_path).clone(), move |conn| {
        db::create_chat(&conn, &token, Some(&title))
    })
    .await
    .map_err(map_domain_error)?;

    Ok(Json(ChatEnvelope { chat }))
}

async fn get_chat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chat_id): Path<String>,
) -> ApiResult<ChatEnvelope> {
    let token = bearer_token(&headers)?;
    let chat = with_db((*state.db_path).clone(), move |conn| {
        db::get_chat_detail(&conn, &token, &chat_id)
    })
    .await
    .map_err(map_domain_error)?;

    Ok(Json(ChatEnvelope { chat }))
}

async fn send_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chat_id): Path<String>,
    Json(payload): Json<SendMessageRequest>,
) -> ApiResult<ChatEnvelope> {
    let token = bearer_token(&headers)?;
    let message = payload.message.trim().to_string();

    if message.is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "Сообщение не должно быть пустым.",
        ));
    }

    let prep_token = token.clone();
    let prep_chat_id = chat_id.clone();
    let prep_message = message.clone();

    let (settings, history): (UserSettings, Vec<models::ChatMessage>) =
        with_db((*state.db_path).clone(), move |conn| {
            db::ensure_token_exists(&conn, &prep_token)?;
            db::ensure_chat_owner(&conn, &prep_token, &prep_chat_id)?;
            let settings = db::get_settings(&conn, &prep_token)?;

            if settings.gemini_api_key.trim().is_empty() {
                return Err(anyhow::anyhow!("gemini key missing"));
            }

            db::add_message(&conn, &prep_chat_id, "user", &prep_message)?;

            Ok((settings, db::get_messages(&conn, &prep_chat_id)?))
        })
        .await
        .map_err(map_domain_error)?;

    let assistant_reply = gemini::generate_reply(
        &state.client,
        &settings.gemini_api_key,
        &settings.model,
        &state.system_prompt,
        &history,
    )
    .await
    .map_err(internal_error)?;

    let final_token = token.clone();
    let final_chat_id = chat_id.clone();
    let chat = with_db((*state.db_path).clone(), move |conn| {
        db::add_message(&conn, &final_chat_id, "model", &assistant_reply)?;
        db::get_chat_detail(&conn, &final_token, &final_chat_id)
    })
    .await
    .map_err(map_domain_error)?;

    Ok(Json(ChatEnvelope { chat }))
}

async fn get_settings(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<UserSettings> {
    let token = bearer_token(&headers)?;
    let settings = with_db((*state.db_path).clone(), move |conn| {
        db::ensure_token_exists(&conn, &token)?;
        db::get_settings(&conn, &token)
    })
    .await
    .map_err(map_domain_error)?;

    Ok(Json(settings))
}

async fn update_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<UpdateSettingsRequest>,
) -> ApiResult<UserSettings> {
    let token = bearer_token(&headers)?;
    let settings = with_db((*state.db_path).clone(), move |conn| {
        db::update_settings(
            &conn,
            &token,
            &payload.gemini_api_key,
            &payload.model,
        )
    })
    .await
    .map_err(map_domain_error)?;

    Ok(Json(settings))
}

fn bearer_token(headers: &HeaderMap) -> Result<String, ApiError> {
    let value = headers
        .get(header::AUTHORIZATION)
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "Токен отсутствует."))?
        .to_str()
        .map_err(|_| ApiError::new(StatusCode::UNAUTHORIZED, "Невалидный заголовок авторизации."))?;

    let token = value
        .strip_prefix("Bearer ")
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "Неверный формат токена."))?;

    Ok(token.to_string())
}

async fn with_db<T, F>(db_path: String, func: F) -> anyhow::Result<T>
where
    T: Send + 'static,
    F: FnOnce(Connection) -> anyhow::Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let conn = Connection::open(db_path)?;
        func(conn)
    })
    .await
    .context("database worker join failure")?
}

fn internal_error(error: anyhow::Error) -> ApiError {
    tracing::error!("{error:#}");
    ApiError::internal("Внутренняя ошибка сервера.")
}

fn map_domain_error(error: anyhow::Error) -> ApiError {
    let message = error.to_string();

    if message.contains("token not found") {
        return ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Токен не найден. Получите его у Telegram-бота.",
        );
    }

    if message.contains("chat not found") {
        return ApiError::new(StatusCode::NOT_FOUND, "Чат не найден.");
    }

    if message.contains("gemini key missing") {
        return ApiError::new(
            StatusCode::BAD_REQUEST,
            "Сначала укажите Gemini API key в настройках.",
        );
    }

    internal_error(error)
}
