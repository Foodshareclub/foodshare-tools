//! LLM translation test (test llm).

use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Instant;

// ============================================================================
// LLM Test (test llm)
// ============================================================================

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LlmTranslateRequest {
    text: String,
    target_language: String,
    source_language: String,
    context: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LlmTranslateResponse {
    translated_text: Option<String>,
    confidence: Option<f64>,
    error: Option<String>,
}

pub async fn run_llm(
    text: &str,
    source: &str,
    target: &str,
    context: &str,
    format: &str,
) -> Result<()> {
    let endpoint = std::env::var("LLM_TRANSLATION_ENDPOINT")
        .unwrap_or_else(|_| "https://translate.foodshare.club/api/translate".to_string());
    let api_key = std::env::var("LLM_TRANSLATION_API_KEY").ok();

    if format == "json" {
        return run_llm_json(&endpoint, api_key.as_deref(), text, source, target, context).await;
    }

    println!("{}", "Testing LLM Translation".bold().cyan());
    println!("{}", "=".repeat(40).dimmed());
    println!("Endpoint: {}", endpoint.cyan());
    println!("Text: \"{}\"", text);
    println!("{} -> {}", source, target);
    println!();

    let start = Instant::now();
    let result =
        send_llm_request(&endpoint, api_key.as_deref(), text, source, target, context).await;
    let elapsed = start.elapsed();

    match result {
        Ok(resp) => {
            if let Some(translated) = &resp.translated_text {
                println!("{} \"{}\"", "OK".green(), translated.green());
            }
            if let Some(conf) = resp.confidence {
                println!("Confidence: {:.0}%", conf * 100.0);
            }
            println!("Time: {}ms", elapsed.as_millis());
            if let Some(err) = resp.error {
                println!("{} {}", "Error:".red(), err);
            }
        }
        Err(e) => println!("{} {}", "FAIL".red(), e),
    }

    Ok(())
}

async fn run_llm_json(
    endpoint: &str,
    api_key: Option<&str>,
    text: &str,
    source: &str,
    target: &str,
    context: &str,
) -> Result<()> {
    let start = Instant::now();
    let result = send_llm_request(endpoint, api_key, text, source, target, context).await;
    let elapsed = start.elapsed();

    let output = match result {
        Ok(resp) => {
            json!({ "success": resp.error.is_none(), "translated_text": resp.translated_text, "confidence": resp.confidence, "response_time_ms": elapsed.as_millis() })
        }
        Err(e) => {
            json!({ "success": false, "error": e.to_string(), "response_time_ms": elapsed.as_millis() })
        }
    };
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}

async fn send_llm_request(
    endpoint: &str,
    api_key: Option<&str>,
    text: &str,
    source: &str,
    target: &str,
    context: &str,
) -> Result<LlmTranslateResponse> {
    let client = reqwest::Client::new();
    let request = LlmTranslateRequest {
        text: text.to_string(),
        source_language: source.to_string(),
        target_language: target.to_string(),
        context: context.to_string(),
    };

    let mut req = client
        .post(endpoint)
        .header("Content-Type", "application/json")
        .json(&request);
    if let Some(key) = api_key {
        req = req.header("X-API-Key", key);
    }

    let response = req.send().await.context("Failed to connect")?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("HTTP {}: {}", status, body);
    }
    response.json().await.context("Failed to parse response")
}
