use anyhow::{anyhow, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::models::ChatMessage;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiRequest {
    contents: Vec<GeminiContent>,
    system_instruction: GeminiInstruction,
    generation_config: GenerationConfig,
}

#[derive(Debug, Serialize)]
struct GeminiInstruction {
    parts: Vec<GeminiPart>,
}

#[derive(Debug, Serialize)]
struct GeminiContent {
    role: String,
    parts: Vec<GeminiPart>,
}

#[derive(Debug, Serialize)]
struct GeminiPart {
    text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GenerationConfig {
    temperature: f32,
    max_output_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct GeminiResponse {
    candidates: Option<Vec<Candidate>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    content: Option<CandidateContent>,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CandidateContent {
    parts: Option<Vec<CandidatePart>>,
}

#[derive(Debug, Deserialize)]
struct CandidatePart {
    text: Option<String>,
}

pub async fn generate_reply(
    client: &Client,
    api_key: &str,
    model: &str,
    system_prompt: &str,
    history: &[ChatMessage],
) -> Result<String> {
    let model_name = model.trim().trim_start_matches("models/");

    let payload = GeminiRequest {
        contents: history
            .iter()
            .map(|message| GeminiContent {
                role: message.role.clone(),
                parts: vec![GeminiPart {
                    text: message.content.clone(),
                }],
            })
            .collect(),
        system_instruction: GeminiInstruction {
            parts: vec![GeminiPart {
                text: system_prompt.to_string(),
            }],
        },
        generation_config: GenerationConfig {
            temperature: 0.35,
            max_output_tokens: 2048,
        },
    };

    let response = client
        .post(format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model_name}:generateContent"
        ))
        .header("x-goog-api-key", api_key.trim())
        .json(&payload)
        .send()
        .await
        .context("failed to call Gemini API")?;

    let status = response.status();
    let body = response.text().await.context("failed to read Gemini body")?;

    if !status.is_success() {
        return Err(anyhow!("Gemini API error ({status}): {body}"));
    }

    let parsed: GeminiResponse =
        serde_json::from_str(&body).context("failed to parse Gemini response")?;

    let text = parsed
        .candidates
        .unwrap_or_default()
        .into_iter()
        .find(|candidate| candidate.finish_reason.as_deref() != Some("SAFETY"))
        .and_then(|candidate| candidate.content)
        .and_then(|content| content.parts)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|part| part.text)
        .collect::<Vec<_>>()
        .join("");

    if text.trim().is_empty() {
        return Ok("[NO CONTENT FOUND]".to_string());
    }

    Ok(text)
}
