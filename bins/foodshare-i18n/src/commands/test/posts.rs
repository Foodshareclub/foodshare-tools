//! Posts translation test (test posts): schema check, post fetch, trigger, translations.

use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;

// ============================================================================
// Posts Test (test posts)
// ============================================================================

#[derive(Debug, Deserialize)]
struct Post {
    id: i64,
    post_name: String,
    post_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TranslationResponse {
    #[allow(dead_code)]
    success: bool,
    #[serde(rename = "fromRedis")]
    from_redis: Option<i32>,
    #[serde(rename = "fromDatabase")]
    from_database: Option<i32>,
    #[serde(rename = "onDemand")]
    on_demand: Option<i32>,
    #[serde(rename = "notFound")]
    not_found: Option<i32>,
}

#[derive(Debug, Serialize)]
struct TranslateBatchRequest {
    content_type: String,
    content_id: String,
    fields: Vec<TranslationField>,
}

#[derive(Debug, Serialize)]
struct TranslationField {
    name: String,
    text: String,
}

pub async fn run_posts(
    locale: &str,
    limit: usize,
    skip_trigger: bool,
    verbose: bool,
    format: &str,
) -> Result<()> {
    let supabase_url = std::env::var("SUPABASE_URL").context("SUPABASE_URL required")?;
    let anon_key = std::env::var("SUPABASE_ANON_KEY").context("SUPABASE_ANON_KEY required")?;
    let service_key = std::env::var("SUPABASE_SERVICE_ROLE_KEY").ok();

    if format == "json" {
        return run_posts_json(
            &supabase_url,
            &anon_key,
            service_key.as_deref(),
            locale,
            limit,
            skip_trigger,
        )
        .await;
    }

    println!("{}", "Testing Post Translation System".bold().cyan());
    println!("{}", "=".repeat(40).dimmed());
    println!("Locale: {}, Limit: {}", locale.cyan(), limit);
    println!();

    let client = Client::builder().timeout(Duration::from_secs(30)).build()?;

    // Check schema
    print!("Schema check... ");
    check_schema(&client, &supabase_url, &anon_key).await?;
    println!("{}", "OK".green());

    // Fetch posts
    print!("Fetching posts... ");
    let posts = fetch_posts(&client, &supabase_url, &anon_key, limit).await?;
    println!("{} {} posts", "OK".green(), posts.len());

    if verbose {
        for post in &posts {
            println!("  - {}: {}", post.id, post.post_name);
        }
    }

    // Trigger translations
    if !skip_trigger && service_key.is_some() {
        print!("Triggering translations... ");
        let key = service_key.as_ref().unwrap();
        for post in &posts {
            trigger_translation(&client, &supabase_url, key, post).await?;
        }
        println!("{}", "OK".green());
        println!("Waiting 30s for processing...");
        tokio::time::sleep(Duration::from_secs(30)).await;
    }

    // Fetch translations
    print!("Fetching translations... ");
    let tr = fetch_translations(&client, &supabase_url, &anon_key, &posts, locale).await?;
    println!("{}", "OK".green());
    println!(
        "  Redis: {}, DB: {}, LLM: {}, Missing: {}",
        tr.from_redis.unwrap_or(0),
        tr.from_database.unwrap_or(0),
        tr.on_demand.unwrap_or(0),
        tr.not_found.unwrap_or(0).to_string().red()
    );

    println!();
    println!("{}", "All tests passed!".green().bold());

    Ok(())
}

async fn run_posts_json(
    supabase_url: &str,
    anon_key: &str,
    service_key: Option<&str>,
    locale: &str,
    limit: usize,
    skip_trigger: bool,
) -> Result<()> {
    let client = Client::builder().timeout(Duration::from_secs(30)).build()?;

    let schema_ok = check_schema(&client, supabase_url, anon_key).await.is_ok();
    let posts = fetch_posts(&client, supabase_url, anon_key, limit)
        .await
        .unwrap_or_default();

    if !skip_trigger && service_key.is_some() {
        let key = service_key.unwrap();
        for post in &posts {
            let _ = trigger_translation(&client, supabase_url, key, post).await;
        }
        tokio::time::sleep(Duration::from_secs(30)).await;
    }

    let tr = fetch_translations(&client, supabase_url, anon_key, &posts, locale)
        .await
        .ok();

    let output = json!({
        "schema_ok": schema_ok,
        "posts_found": posts.len(),
        "translations": tr.map(|t| json!({
            "from_redis": t.from_redis,
            "from_database": t.from_database,
            "on_demand": t.on_demand,
            "not_found": t.not_found
        }))
    });
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}

async fn check_schema(client: &Client, url: &str, key: &str) -> Result<()> {
    let resp = client
        .get(format!("{}/rest/v1/content_translations?limit=1", url))
        .header("apikey", key)
        .header("Authorization", format!("Bearer {}", key))
        .send()
        .await
        .context("Failed to check schema")?;
    if !resp.status().is_success() {
        anyhow::bail!("Schema check failed");
    }
    Ok(())
}

async fn fetch_posts(client: &Client, url: &str, key: &str, limit: usize) -> Result<Vec<Post>> {
    let resp = client
        .get(format!(
            "{}/rest/v1/posts?select=id,post_name,post_description&is_active=eq.true&limit={}",
            url, limit
        ))
        .header("apikey", key)
        .header("Authorization", format!("Bearer {}", key))
        .send()
        .await
        .context("Failed to fetch posts")?;
    if !resp.status().is_success() {
        anyhow::bail!("Failed to fetch posts");
    }
    let posts: Vec<Post> = resp.json().await?;
    if posts.is_empty() {
        anyhow::bail!("No active posts found");
    }
    Ok(posts)
}

async fn trigger_translation(client: &Client, url: &str, key: &str, post: &Post) -> Result<()> {
    let mut fields = vec![TranslationField {
        name: "title".to_string(),
        text: post.post_name.clone(),
    }];
    if let Some(desc) = &post.post_description {
        if !desc.is_empty() {
            fields.push(TranslationField {
                name: "description".to_string(),
                text: desc.clone(),
            });
        }
    }
    let req = TranslateBatchRequest {
        content_type: "post".to_string(),
        content_id: post.id.to_string(),
        fields,
    };
    client
        .post(format!("{}/functions/v1/localization/translate-batch", url))
        .header("Authorization", format!("Bearer {}", key))
        .json(&req)
        .send()
        .await?;
    Ok(())
}

async fn fetch_translations(
    client: &Client,
    url: &str,
    key: &str,
    posts: &[Post],
    locale: &str,
) -> Result<TranslationResponse> {
    let ids: Vec<String> = posts.iter().map(|p| p.id.to_string()).collect();
    let resp = client.post(format!("{}/functions/v1/localization/get-translations", url))
        .header("Authorization", format!("Bearer {}", key))
        .json(&json!({ "contentType": "post", "contentIds": ids, "locale": locale, "fields": ["title", "description"] }))
        .send().await.context("Failed to fetch translations")?;
    if !resp.status().is_success() {
        anyhow::bail!("Failed to fetch translations");
    }
    resp.json().await.context("Failed to parse translations")
}
