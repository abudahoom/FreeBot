use crate::db::{Content, Message};
use reqwest::{header::HeaderValue, redirect::Policy, Client};
use serde_json::{json, Value};
use std::time::Duration;
pub const MODEL: &str = "gemini-3.5-flash-lite";
pub const NETWORK: &str = "Can't reach Gemini. Check your connection and retry.";
pub const AUTH: &str = "Gemini rejected this key or project. Check Providers.";
const HOST: &str = "https://generativelanguage.googleapis.com/v1beta/models";
pub fn client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(180))
        .redirect(Policy::none())
        .build()
        .map_err(|_| NETWORK.into())
}
pub fn header(key: &str) -> Result<HeaderValue, String> {
    let mut h = HeaderValue::from_str(key).map_err(|_| AUTH)?;
    h.set_sensitive(true);
    Ok(h)
}
fn status(code: u16) -> Result<(), String> {
    match code {
        200..=299 => Ok(()),
        400 | 401 | 403 => Err(AUTH.into()),
        429 => Err("Rate limited by Gemini. Retry after your quota resets.".into()),
        404 => Err("Gemini 3.5 Flash-Lite is unavailable for this project.".into()),
        _ => Err(format!("Gemini returned HTTP {code}. Try again later.")),
    }
}
pub async fn test(key: &str) -> Result<(), String> {
    let response = client()?
        .get(format!("{HOST}/{MODEL}"))
        .header("x-goog-api-key", header(key)?)
        .send()
        .await
        .map_err(|_| NETWORK)?;
    status(response.status().as_u16())
}
fn item(role: &str, c: &Content) -> Value {
    let mut parts = vec![];
    if !c.text.trim().is_empty() {
        parts.push(json!({"text":c.text}))
    }
    if let Some(f) = &c.file {
        parts.push(json!({"text":format!("Attached text file {}\n{}",f.name,f.text)}))
    }
    json!({"role":role,"parts":parts})
}
pub fn body(history: &[Message], input: &Content) -> Value {
    let mut items: Vec<_> = history.iter().map(|m| item(&m.role, &m.content)).collect();
    items.push(item("user", input));
    json!({"contents":items})
}
#[cfg(test)]
pub async fn consume(
    response: reqwest::Response,
    emit: impl FnMut(String),
) -> Result<String, String> {
    status(response.status().as_u16())?;
    super::http::consume(response, super::catalog::model(MODEL)?, emit)
        .await
        .map(|a| a.text)
        .map_err(|e| e.message().into())
}
