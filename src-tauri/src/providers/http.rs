use super::{catalog::Model, gemini, vault, Answer, Failure as F};
use crate::db::{now, Content, Message};
use reqwest::{header::RETRY_AFTER, Response};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
const ZEN: &str = "https://opencode.ai/inference/openai/v1";
const ANTHROPIC: &str = "https://api.anthropic.com/v1";
const INTERRUPTED: F = F::Other("The stream ended early. Your draft was kept.");
pub fn transcript(h: &[Message], input: &Content) -> Vec<Value> {
    h.iter()
        .map(|m| {
            (
                if m.role == "model" {
                    "assistant"
                } else {
                    "user"
                },
                &m.content,
            )
        })
        .chain(std::iter::once(("user", input)))
        .map(|(role, c)| {
            let mut text = c.text.clone();
            if let Some(f) = &c.file {
                text.push_str(&format!("\nAttached text file {}\n{}", f.name, f.text));
            }
            json!({"role":role,"content":text})
        })
        .collect()
}
pub fn classify(code: u16, brief: &str, retry: u64) -> F {
    let l = brief.to_ascii_lowercase();
    if code == 429 || code == 402 {
        if code == 402
            || [
                "daily",
                "perday",
                "per_day",
                "freeusagelimit",
                "free usage limit",
                "insufficient_quota",
                "quota exhausted",
                "usage_limit_reached",
                "credit balance",
                "plan limit",
            ]
            .iter()
            .any(|s| l.contains(s))
        {
            return F::Quota((retry > 0).then(|| now() + retry.min(604800) as i64 * 1000));
        }
        return F::Rate(retry);
    }
    match code {
        401 | 403 => F::Auth,
        404 | 410 => F::Unavailable,
        408 | 500..=599 => F::Network,
        400 if l.contains("api_key_invalid") => F::Auth,
        400 => {
            F::Other("The model rejected the request. Check the key, file size and context length.")
        }
        _ => F::Other("The provider could not complete this request."),
    }
}
async fn checked(r: Response) -> Result<Response, F> {
    if r.status().is_success() {
        return Ok(r);
    }
    let code = r.status().as_u16();
    let wait = r
        .headers()
        .get(RETRY_AFTER)
        .and_then(|s| s.to_str().ok())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let msg = r.text().await.unwrap_or_default();
    Err(classify(code, &msg, wait))
}
pub async fn probe(m: &Model) -> Result<(), String> {
    let key = vault::read(&vault::for_provider(&m.provider)?)?;
    let client = gemini::client()?;
    if m.provider == "gemini" {
        return gemini::test(key.as_deref().ok_or("Add a Gemini key first.")?).await;
    }
    if m.provider == "opencode" {
        let r = client
            .get("https://opencode.ai/zen/v1/models")
            .send()
            .await
            .map_err(|_| "Can't reach the OpenCode catalog.")?;
        let v = r
            .json::<Value>()
            .await
            .map_err(|_| "Could not read the model list.")?;
        return if v["data"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v["id"] == m.id))
        {
            Ok(())
        } else {
            Err("This free model has left the OpenCode catalog.".into())
        };
    }
    let r = client
        .get(format!("{ANTHROPIC}/models/{}", m.id))
        .header("anthropic-version", "2023-06-01")
        .header(
            "x-api-key",
            gemini::header(key.as_deref().ok_or("Add your Anthropic key.")?)?,
        )
        .send()
        .await
        .map_err(|_| "Can't reach Anthropic.")?;
    checked(r).await.map(|_| ()).map_err(|e| e.message().into())
}
pub async fn run(
    m: &Model,
    h: &[Message],
    input: &Content,
    emit: impl FnMut(String),
) -> Result<Answer, F> {
    let key = vault::read(&vault::for_provider(&m.provider).map_err(|_| F::Auth)?)
        .map_err(|_| F::Auth)?;
    let client = gemini::client().map_err(|_| F::Network)?;
    let header = || gemini::header(key.as_deref().ok_or(F::Auth)?).map_err(|_| F::Auth);
    let messages = transcript(h, input);
    let req=match m.provider.as_str(){
 "opencode"=>{
 let responses=m.id=="muse-ember-1.1-free";
 let (path,body)=if responses{("responses",json!({"model":m.id,"stream":true,"input":messages,"store":false}))}else{("chat/completions",json!({"model":m.id,"stream":true,"messages":messages,"stream_options":{"include_usage":true}}))};
 let req=client.post(format!("{ZEN}/{path}")).json(&body);
 if let Some(k)=key{req.bearer_auth(k.as_str())}else{req}
 },
 "gemini"=>client.post(format!("https://generativelanguage.googleapis.com/v1beta/models/{}:streamGenerateContent?alt=sse",m.id)).header("x-goog-api-key",header()?).json(&gemini::body(h,input)),
 "claude"=>client.post(format!("{ANTHROPIC}/messages")).header("x-api-key",header()?).header("anthropic-version","2023-06-01").json(&json!({"model":m.id,"messages":messages,"max_tokens":4096,"stream":true})),
 _=>return Err(F::Unavailable)
 };
    let r = checked(req.send().await.map_err(|_| F::Network)?).await?;
    consume(r, m, emit).await
}
fn tokens(a: &mut Answer, v: &Value) {
    for key in [
        "input_tokens",
        "prompt_tokens",
        "promptTokenCount",
        "inputTokens",
    ] {
        if let Some(n) = v[key].as_i64() {
            a.input = Some(n)
        }
    }
    for key in [
        "output_tokens",
        "completion_tokens",
        "candidatesTokenCount",
        "outputTokens",
    ] {
        if let Some(n) = v[key].as_i64() {
            a.output = Some(n)
        }
    }
}
fn part(a: &mut Answer, v: &Value) -> Result<bool, F> {
    if !v["error"].is_null() || v["type"] == "response.failed" {
        return Err(classify(
            v["error"]["code"].as_u64().unwrap_or(500) as u16,
            &v.to_string(),
            0,
        ));
    }
    for src in [
        &v["usage"],
        &v["response"]["usage"],
        &v["message"]["usage"],
        &v["usageMetadata"],
    ] {
        tokens(a, src)
    }
    let mut done = false;
    if v["promptFeedback"]["blockReason"].is_string() {
        return Err(F::Other("The provider blocked this prompt."));
    }
    let c = &v["candidates"][0];
    if let Some(parts) = c["content"]["parts"].as_array() {
        for p in parts {
            if p["thought"] != true {
                a.text.push_str(p["text"].as_str().unwrap_or(""))
            }
        }
    }
    if let Some(f) = c["finishReason"].as_str() {
        if !matches!(f, "STOP" | "MAX_TOKENS") {
            return Err(F::Other("Gemini stopped this reply."));
        }
        done = true
    }
    if let Some(s) = v["choices"][0]["delta"]["content"].as_str() {
        a.text.push_str(s)
    }
    if v["choices"][0]["finish_reason"].is_string() {
        done = true
    }
    match v["type"].as_str() {
        Some("response.output_text.delta") => a.text.push_str(v["delta"].as_str().unwrap_or("")),
        Some("content_block_delta") if v["delta"]["type"] == "text_delta" => {
            a.text.push_str(v["delta"]["text"].as_str().unwrap_or(""))
        }
        Some("message_stop" | "response.completed") => done = true,
        _ => (),
    }
    Ok(done)
}
pub async fn consume(
    mut response: Response,
    m: &Model,
    mut emit: impl FnMut(String),
) -> Result<Answer, F> {
    let mut a = Answer {
        provider: m.provider.clone(),
        model: m.id.clone(),
        ..Default::default()
    };
    let mut pending = vec![];
    let mut done = false;
    let mut sent = 0;
    let mut last = Instant::now();
    while let Some(chunk) = response.chunk().await.map_err(|_| F::Network)? {
        pending.extend_from_slice(&chunk);
        if pending.len() > 4194304 {
            return Err(INTERRUPTED);
        }
        while let Some(i) = pending.iter().position(|b| *b == b'\n') {
            let line: Vec<_> = pending.drain(..=i).collect();
            let Some(data) = line.strip_prefix(b"data:") else {
                continue;
            };
            if data.trim_ascii() == b"[DONE]" {
                done = true;
                continue;
            }
            let v = serde_json::from_slice(data).map_err(|_| INTERRUPTED)?;
            done |= part(&mut a, &v)?;
            if a.text.len() > 4194304 {
                return Err(INTERRUPTED);
            }
            if a.text.len() > sent && (sent == 0 || last.elapsed() >= Duration::from_millis(35)) {
                emit(a.text[sent..].into());
                sent = a.text.len();
                last = Instant::now()
            }
        }
    }
    if !done || a.text.trim().is_empty() {
        return Err(INTERRUPTED);
    }
    if sent < a.text.len() {
        emit(a.text[sent..].into())
    }
    Ok(a)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        for (v, token) in [
            (json!({"choices":[{"delta":{"content":"chat"}}]}), "chat"),
            (
                json!({"type":"response.output_text.delta","delta":"muse"}),
                "muse",
            ),
            (
                json!({"type":"content_block_delta","delta":{"type":"text_delta","text":"claude"}}),
                "claude",
            ),
        ] {
            let mut a = Answer::default();
            part(&mut a, &v).unwrap();
            assert_eq!(a.text, token)
        }
    }
    #[test]
    fn plan_and_minute_are_distinct() {
        assert_eq!(classify(429, "FreeUsageLimitError", 0), F::Quota(None));
        assert_eq!(classify(429, "per minute", 7), F::Rate(7));
    }
}
