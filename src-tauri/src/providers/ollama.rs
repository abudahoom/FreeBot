use super::{catalog::Model, codex, http, Answer, Failure as F};
use crate::db::{Content, Message};
use reqwest::{redirect::Policy, Client};
use serde_json::{json, Value};
use std::{env, net::TcpListener, path::PathBuf, process::Stdio, time::Duration};
use tokio::time::sleep;

const OFF: F = F::Other("Local model unavailable. Check the installed Ollama model in Providers.");
pub fn binary() -> Option<PathBuf> {
    let bin = PathBuf::from(env::var_os("LOCALAPPDATA")?).join("Programs/Ollama/ollama.exe");
    bin.is_file().then_some(bin)
}
pub fn installed(id: &str) -> bool {
    let Some(name) = id.strip_prefix("ollama/") else {
        return false;
    };
    let Some((model, tag)) = name.split_once(':') else {
        return false;
    };
    if ![model, tag]
        .iter()
        .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    {
        return false;
    }
    env::var_os("USERPROFILE").is_some_and(|home| {
        PathBuf::from(home)
            .join(".ollama/models/manifests/registry.ollama.ai/library")
            .join(model)
            .join(tag)
            .is_file()
    })
}

// Launch only a loopback server for this turn. The shared job guard also
// terminates the model runner when generation is stopped or times out.
pub async fn run(
    m: &Model,
    history: &[Message],
    input: &Content,
    emit: impl FnMut(String),
) -> Result<Answer, F> {
    run_capped(m, history, input, emit, None).await
}
pub async fn run_capped(
    m: &Model,
    history: &[Message],
    input: &Content,
    emit: impl FnMut(String),
    limit: Option<u32>,
) -> Result<Answer, F> {
    if !installed(&m.id) {
        return Err(OFF);
    }
    let model = m.id.strip_prefix("ollama/").ok_or(OFF)?;
    let socket = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| OFF)?;
    let addr = socket.local_addr().map_err(|_| OFF)?;
    let url = format!("http://{addr}");
    let dir = tempfile::tempdir().map_err(|_| OFF)?;
    let mut cmd = codex::isolated(binary().ok_or(OFF)?);
    cmd.env("OLLAMA_HOST", addr.to_string())
        .env("OLLAMA_NO_CLOUD", "1")
        .env("OLLAMA_NOPRUNE", "1")
        .current_dir(dir.path())
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    drop(socket);
    let mut child = cmd.spawn().map_err(|_| OFF)?;
    let _job = codex::hold(&child).map_err(|_| OFF)?;
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(195))
        .build()
        .map_err(|_| OFF)?;
    for _ in 0..60 {
        sleep(Duration::from_millis(150)).await;
        if child.try_wait().map_err(|_| OFF)?.is_some() {
            return Err(OFF);
        }
        let Ok(r) = client
            .get(format!("{url}/api/tags"))
            .timeout(Duration::from_secs(2))
            .send()
            .await
        else {
            continue;
        };
        let list = r.json::<Value>().await.map_err(|_| OFF)?;
        if !list["models"].as_array().is_some_and(|a| {
            a.iter()
                .any(|v| v["name"] == model && !v["remote_host"].is_string())
        }) {
            return Err(OFF);
        }
        let mut payload = json!({
            "model":model,"messages":http::transcript(history,input),"stream":true,
            "stream_options":{"include_usage":true}
        });
        if let Some(max) = limit {
            payload["max_tokens"] = json!(max);
        }
        let r = client
            .post(format!("{url}/v1/chat/completions"))
            .json(&payload)
            .send()
            .await
            .map_err(|_| OFF)?;
        if !r.status().is_success() {
            return Err(OFF);
        }
        return http::consume(r, m, emit).await.map_err(|_| OFF);
    }
    Err(OFF)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires an installed Gemma 3 model in Ollama"]
    async fn local_hello() {
        let model = crate::providers::catalog::model("ollama/gemma3:latest").unwrap();
        let answer = run(
            model,
            &[],
            &Content {
                text: "Hello".into(),
                file: None,
            },
            |_| {},
        )
        .await
        .unwrap();
        assert!(!answer.text.trim().is_empty());
        assert_eq!(answer.provider, "ollama");
    }
}
