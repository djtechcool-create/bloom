//! Claude plan usage (the 5-hour and weekly windows) for the island's Claude
//! panel. Reads Claude Code's saved sign-in and asks Anthropic's usage
//! endpoint, the same one Claude Code's `/usage` shows. No prompt is sent, so
//! it spends no tokens. Answers are cached so an open panel asks at most once
//! a minute.

use serde::Serialize;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
/// Claude Code's OAuth token endpoint and its public client id.
const TOKEN_URL: &str = "https://console.anthropic.com/v1/oauth/token";
const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
/// Renew a little before the expiry, so a request never races it.
const EXPIRY_MARGIN_MS: i64 = 60_000;
/// How long an answer is reused.
const FRESH_FOR: Duration = Duration::from_secs(60);

#[derive(Clone, Serialize)]
pub struct UsageWindow {
    /// Percent used, 0–100.
    pub used: f64,
    /// When the window starts over (RFC 3339), if known.
    pub resets_at: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeUsage {
    /// "ready", "signIn" (no Claude Code sign-in found) or "unavailable".
    pub state: &'static str,
    pub five_hour: Option<UsageWindow>,
    pub seven_day: Option<UsageWindow>,
    /// When the numbers were read (Unix ms); 0 when there are none.
    pub updated_at: i64,
    /// The last read failed, so these are older numbers.
    pub stale: bool,
}

/// The last answer, when it was asked, and the last good answer.
struct Cache {
    asked: Instant,
    latest: ClaudeUsage,
    good: Option<ClaudeUsage>,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

#[tauri::command]
pub async fn get_claude_usage(force: Option<bool>) -> Result<ClaudeUsage, String> {
    let force = force.unwrap_or(false);
    let mut good = None;
    if let Ok(cache) = CACHE.lock() {
        if let Some(cache) = cache.as_ref() {
            if !force && cache.asked.elapsed() < FRESH_FOR {
                return Ok(cache.latest.clone());
            }
            good = cache.good.clone();
        }
    }
    let mut usage = fetch().await;
    crate::diagnostics::record(
        "claude_usage",
        &format!(
            "state={} five_hour={:?} seven_day={:?}",
            usage.state,
            usage.five_hour.as_ref().map(|w| w.used),
            usage.seven_day.as_ref().map(|w| w.used)
        ),
    );
    if usage.state == "ready" {
        usage.updated_at = now_ms();
        good = Some(usage.clone());
    } else if usage.state == "unavailable" {
        // A failed read (offline, rate limited) keeps the last numbers.
        if let Some(previous) = &good {
            usage = ClaudeUsage {
                stale: true,
                ..previous.clone()
            };
        }
    }
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some(Cache {
            asked: Instant::now(),
            latest: usage.clone(),
            good,
        });
    }
    Ok(usage)
}

fn status(state: &'static str) -> ClaudeUsage {
    ClaudeUsage {
        state,
        five_hour: None,
        seven_day: None,
        updated_at: 0,
        stale: false,
    }
}

fn credentials_path() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".claude")))
        .map(|root| root.join(".credentials.json"))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

async fn fetch() -> ClaudeUsage {
    let Some(path) = credentials_path() else {
        return status("signIn");
    };
    let Ok(contents) = std::fs::read(&path) else {
        return status("signIn");
    };
    let Ok(mut credentials) = serde_json::from_slice::<Value>(&contents) else {
        return status("unavailable");
    };
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
    else {
        return status("unavailable");
    };
    // The file is renewed only while Claude Code runs; renew it as Claude
    // Code does when it has expired.
    let mut renewed = false;
    if expired(&credentials) {
        if let Some(fresh) = renew(&client, &path, &credentials).await {
            credentials = fresh;
            renewed = true;
        }
    }
    let Some(token) = access_token(&credentials) else {
        return status("signIn");
    };
    let mut response = match request(&client, &token).await {
        Some(response) => response,
        None => return status("unavailable"),
    };
    if !renewed && matches!(response.status().as_u16(), 401 | 403) {
        let token = renew(&client, &path, &credentials)
            .await
            .and_then(|fresh| access_token(&fresh));
        if let Some(token) = token {
            response = match request(&client, &token).await {
                Some(response) => response,
                None => return status("unavailable"),
            };
        }
    }
    if matches!(response.status().as_u16(), 401 | 403) {
        return status("signIn");
    }
    if !response.status().is_success() {
        crate::diagnostics::record(
            "claude_usage_error",
            &format!("status {}", response.status().as_u16()),
        );
        return status("unavailable");
    }
    let Ok(body) = response.text().await else {
        return status("unavailable");
    };
    let Ok(value) = serde_json::from_str::<Value>(&body) else {
        return status("unavailable");
    };
    parse(&value)
}

fn parse(value: &Value) -> ClaudeUsage {
    let window = |key: &str| {
        let entry = value.get(key)?;
        Some(UsageWindow {
            used: entry.get("utilization")?.as_f64()?.clamp(0.0, 100.0),
            resets_at: entry
                .get("resets_at")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
    };
    let five_hour = window("five_hour");
    let seven_day = window("seven_day");
    if five_hour.is_none() && seven_day.is_none() {
        return status("unavailable");
    }
    ClaudeUsage {
        state: "ready",
        five_hour,
        seven_day,
        updated_at: 0,
        stale: false,
    }
}

fn access_token(credentials: &Value) -> Option<String> {
    credentials
        .pointer("/claudeAiOauth/accessToken")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
}

fn expired(credentials: &Value) -> bool {
    credentials
        .pointer("/claudeAiOauth/expiresAt")
        .and_then(Value::as_i64)
        .is_some_and(|expires| expires - EXPIRY_MARGIN_MS <= now_ms())
}

async fn request(client: &reqwest::Client, token: &str) -> Option<reqwest::Response> {
    client
        .get(USAGE_URL)
        .bearer_auth(token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .send()
        .await
        .map_err(|error| crate::diagnostics::record("claude_usage_error", &error.to_string()))
        .ok()
}

/// Asks for a new access token with the saved refresh token and saves the
/// result over `path`, keeping every other field. Tokens are never logged.
async fn renew(client: &reqwest::Client, path: &Path, credentials: &Value) -> Option<Value> {
    let now = now_ms();
    let refresh = credentials
        .pointer("/claudeAiOauth/refreshToken")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())?;
    if credentials
        .pointer("/claudeAiOauth/refreshTokenExpiresAt")
        .and_then(Value::as_i64)
        .is_some_and(|expires| expires <= now)
    {
        return None;
    }
    let body = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh,
        "client_id": CLIENT_ID,
    });
    let response = client
        .post(TOKEN_URL)
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let answer = serde_json::from_str::<Value>(&response.text().await.ok()?).ok()?;
    let access = answer
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())?;
    let mut fresh = credentials.clone();
    let oauth = fresh.get_mut("claudeAiOauth")?.as_object_mut()?;
    oauth.insert("accessToken".into(), Value::from(access));
    if let Some(refresh) = answer
        .get("refresh_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
    {
        oauth.insert("refreshToken".into(), Value::from(refresh));
    }
    if let Some(seconds) = answer.get("expires_in").and_then(Value::as_i64) {
        oauth.insert("expiresAt".into(), Value::from(now + seconds * 1000));
    }
    // Written beside it and moved over it, so a crash never leaves half a file.
    let temporary = path.with_extension("json.bloom-tmp");
    let saved = serde_json::to_vec(&fresh)
        .ok()
        .and_then(|bytes| std::fs::write(&temporary, bytes).ok())
        .and_then(|()| std::fs::rename(&temporary, path).ok());
    if saved.is_none() {
        let _ = std::fs::remove_file(&temporary);
    }
    Some(fresh)
}
