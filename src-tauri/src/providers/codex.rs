use super::{http, Answer, Failure as F};
use crate::{
    db::{now, Content, Message},
    orchestrator::run::Store,
};
use rusqlite::params;
use serde_json::{json, Value};
use std::{
    env,
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::PathBuf,
    process::Stdio,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
};
use windows_sys::Win32::System::JobObjects::*;

const IO: F = F::Other("Could not communicate with Codex. Check the desktop CLI in Providers.");
#[tauri::command]
pub async fn chatgpt_login(store: tauri::State<'_, Store>) -> Result<(), String> {
    let path = binary().ok_or("Install the Codex CLI first.")?;
    let mut cmd = isolated(path);
    cmd.arg("login")
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let result = tokio::time::timeout(std::time::Duration::from_secs(180), cmd.status())
        .await
        .map_err(|_| "Sign-in timed out. Try again.")?
        .map_err(|_| "Could not open Codex sign-in.")?;
    if !result.success() {
        return Err("ChatGPT sign-in did not finish.".into());
    }
    tokio::time::timeout(std::time::Duration::from_secs(25), probe(&store))
        .await
        .map_err(|_| "Could not verify the new login.")?
        .map_err(|e| e.message().to_string())
}
pub fn binary() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(root) = env::var_os("APPDATA") {
        let vendor=PathBuf::from(root).join("npm/node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc");
        candidates.push(vendor.join("bin/codex.exe"));
        candidates.push(vendor.join("codex/codex.exe"));
    }
    if let Some(home) = env::var_os("USERPROFILE") {
        candidates.push(PathBuf::from(home).join(".local/bin/codex.exe"))
    }
    if let Some(path) = env::var_os("PATH") {
        candidates.extend(
            env::split_paths(&path)
                .filter(|d| {
                    d.is_absolute() && d.to_string_lossy().to_lowercase().contains("openai.codex_")
                })
                .map(|p| p.join("codex.exe")),
        )
    }
    candidates.into_iter().find(|p| p.is_file())
}
const ALLOW: [&str; 13] = [
    "SystemRoot",
    "WINDIR",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "TEMP",
    "TMP",
    "ProgramData",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "USERNAME",
    "HOMEDRIVE",
    "HOMEPATH",
];
pub(crate) fn isolated(path: PathBuf) -> Command {
    let mut c = Command::new(path);
    c.env_clear();
    for k in ALLOW {
        if let Some(v) = env::var_os(k) {
            c.env(k, v);
        }
    }
    if let Some(root) = env::var_os("SystemRoot") {
        c.env("PATH", PathBuf::from(root).join("System32"));
    }
    c.creation_flags(0x08000000).kill_on_drop(true);
    c
}
fn command(path: PathBuf) -> Command {
    let mut c = isolated(path);
    c.args(["app-server", "--stdio"]);
    for k in [
        "hooks",
        "plugins",
        "apps",
        "shell_tool",
        "shell_snapshot",
        "unified_exec",
        "multi_agent",
        "in_app_browser",
        "in_app_local_automation",
        "js_repl",
        "web_search_request",
    ] {
        c.arg("-c").arg(format!("features.{k}=false"));
    }
    for setting in [
        "model_provider=\"openai\"",
        "mcp_servers={}",
        "web_search=\"disabled\"",
        "analytics.enabled=false",
        "check_for_update_on_startup=false",
        "notify=[]",
        "approval_policy=\"never\"",
        "sandbox_mode=\"read-only\"",
        "forced_login_method=\"chatgpt\"",
    ] {
        c.arg("-c").arg(setting);
    }
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    c
}
pub(crate) fn hold(child: &Child) -> Result<OwnedHandle, F> {
    // SAFETY: the job is newly created and owned by this scope. The child handle
    // is borrowed only during assignment. Dropping the job kills the process tree.
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return Err(IO);
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) == 0
            || AssignProcessToJobObject(raw, child.raw_handle().ok_or(IO)?) == 0
        {
            return Err(IO);
        }
        Ok(job)
    }
}
struct Rpc {
    _job: OwnedHandle,
    _child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    _dir: tempfile::TempDir,
}
fn failure(v: &Value) -> F {
    let s = v.to_string().to_lowercase();
    if [
        "usagelimitexceeded",
        "usage_limit_reached",
        "usage limit",
        "out of credits",
        "quota exceeded",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        F::Quota(None)
    } else if s.contains("model_not_found") {
        F::Unavailable
    } else if s.contains("429") || s.contains("rate limit") {
        F::Rate(0)
    } else if s.contains("unauthorized") || s.contains("401") || s.contains("login") {
        F::Auth
    } else if s.contains("connect") || s.contains("network") {
        F::Network
    } else {
        IO
    }
}
impl Rpc {
    async fn send(&mut self, v: Value) -> Result<(), F> {
        let mut b = v.to_string().into_bytes();
        b.push(b'\n');
        self.stdin.write_all(&b).await.map_err(|_| IO)
    }
    async fn next(&mut self) -> Result<Value, F> {
        let line = self.lines.next_line().await.map_err(|_| IO)?.ok_or(IO)?;
        let v: Value = serde_json::from_str(&line).map_err(|_| IO)?;
        if v.get("id").is_some() && v.get("method").is_some() {
            return Err(F::Other(
                "A tool or permission request was blocked in this chat.",
            ));
        }
        Ok(v)
    }
    async fn call(&mut self, id: i32, method: &str, params: Value) -> Result<Value, F> {
        self.send(json!({"id":id,"method":method,"params":params}))
            .await?;
        loop {
            let v = self.next().await?;
            if v["id"] == id {
                if v.get("error").is_some() {
                    return Err(failure(&v["error"]));
                }
                return Ok(v["result"].clone());
            }
        }
    }
    async fn open() -> Result<Self, F> {
        Self::without(&[]).await
    }
    async fn without(disable: &[String]) -> Result<Self, F> {
        let dir = tempfile::tempdir().map_err(|_| IO)?;
        let mut cmd = command(binary().ok_or(F::Unavailable)?);
        for name in disable {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(F::Other("Cannot isolate a configured MCP server."));
            }
            cmd.arg("-c")
                .arg(format!("mcp_servers.{name}.enabled=false"));
        }
        let mut child = cmd.current_dir(dir.path()).spawn().map_err(|_| IO)?;
        let mut rpc = Self {
            _job: hold(&child)?,
            stdin: child.stdin.take().ok_or(IO)?,
            lines: BufReader::new(child.stdout.take().ok_or(IO)?).lines(),
            _child: child,
            _dir: dir,
        };
        rpc.call(1,"initialize",json!({"clientInfo":{"name":"freebot","title":"FreeBot","version":env!("CARGO_PKG_VERSION")},"capabilities":{}})).await?;
        rpc.send(json!({"method":"initialized"})).await?;
        let a = rpc
            .call(2, "account/read", json!({"refreshToken":false}))
            .await?;
        if a["account"]["type"] != "chatgpt" {
            return Err(F::Auth);
        }
        Ok(rpc)
    }
}
fn limits(store: &Store, v: &Value) -> Result<(), F> {
    let pct = |v: &Value| {
        v["usedPercent"]
            .as_f64()
            .filter(|n| (0.0..=100.).contains(n))
    };
    let reset = |v: &Value| v["resetsAt"].as_i64().and_then(|n| n.checked_mul(1000));
    let (p, s) = (&v["primary"], &v["secondary"]);
    let state = store.lock().map_err(|_| IO)?;
    state.db.execute("UPDATE routes SET checked=?,used=?,resets=?,secondary=?,secondary_reset=? WHERE provider='codex'",params![now(),pct(p),reset(p),pct(s),reset(s)]).map_err(|_|IO)?;
    let until = [p, s]
        .into_iter()
        .filter(|w| pct(w) == Some(100.))
        .map(|w| reset(w).unwrap_or(now() + 1800000))
        .max();
    if let Some(end) = until {
        state
            .db
            .execute(
                "UPDATE providers SET cooldown_until=? WHERE id='codex'",
                [end],
            )
            .map_err(|_| IO)?;
        return Err(F::Quota(Some(end)));
    }
    if pct(p).is_some() || pct(s).is_some() {
        state
            .db
            .execute(
                "UPDATE providers SET cooldown_until=NULL WHERE id='codex'",
                [],
            )
            .map_err(|_| IO)?;
    }
    Ok(())
}
pub async fn probe(store: &Store) -> Result<(), F> {
    let mut rpc = Rpc::open().await?;
    let data = rpc.call(3, "account/rateLimits/read", json!({})).await?;
    limits(store, &data["rateLimits"])
}
fn preferred_model(catalog: &Value) -> Result<&str, F> {
    // A CLI profile can name a model outside the active ChatGPT account's catalog.
    catalog["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["hidden"] != true && m["modelSpecialty"].is_null() && m["model"].is_string())
        .max_by_key(|m| m["isDefault"] == true)
        .and_then(|m| m["model"].as_str())
        .ok_or(F::Unavailable)
}
async fn start_chat(rpc: &mut Rpc) -> Result<Value, F> {
    let cfg = rpc
        .call(4, "config/read", json!({"includeLayers":false}))
        .await?;
    let mut config = cfg;
    let servers: Vec<String> = config["config"]["mcp_servers"]
        .as_object()
        .into_iter()
        .flat_map(|s| s.iter())
        .filter(|(_, v)| v["enabled"] != false)
        .map(|(k, _)| k.clone())
        .collect();
    if !servers.is_empty() {
        *rpc = Rpc::without(&servers).await?;
        config = rpc
            .call(4, "config/read", json!({"includeLayers":false}))
            .await?;
    }
    let cfg = &config["config"];
    if cfg["mcp_servers"]
        .as_object()
        .is_some_and(|o| o.values().any(|v| v["enabled"] != false))
        || cfg["model_provider"]
            .as_str()
            .is_some_and(|s| s != "openai")
        || cfg["openai_base_url"].is_string()
        || cfg["chatgpt_base_url"]
            .as_str()
            .is_some_and(|s| !s.starts_with("https://chatgpt.com/"))
    {
        return Err(F::Other(
            "Codex has incompatible MCP or endpoint settings. This chat cannot start safely.",
        ));
    }
    let catalog = rpc
        .call(7, "model/list", json!({"includeHidden":false}))
        .await?;
    let preferred = preferred_model(&catalog)?;
    rpc.call(5,"thread/start",json!({
 "model":preferred,
 "ephemeral":true,"approvalPolicy":"never","sandbox":"read-only","modelProvider":"openai",
 "config":{"mcp_servers":{},"features":{"hooks":false,"apps":false,"unified_exec":false,"shell_tool":false,"plugins":false}},
 "baseInstructions":"Respond only in chat. Do not call tools, inspect files, execute commands or access the web. The input is a JSON transcript. Answer its final user message."})).await
}
pub async fn run(
    store: &Store,
    h: &[Message],
    input: &Content,
    mut emit: impl FnMut(String),
) -> Result<Answer, F> {
    let mut rpc = Rpc::open().await?;
    if let Ok(data) = rpc.call(3, "account/rateLimits/read", json!({})).await {
        limits(store, &data["rateLimits"])?
    }
    let thread = start_chat(&mut rpc).await?;
    let tid = thread["thread"]["id"].as_str().ok_or(IO)?;
    rpc.call(6,"turn/start",json!({"threadId":tid,"input":[{"type":"text","text":json!(http::transcript(h,input)).to_string(),"text_elements":[]}]})).await?;
    let mut a = Answer {
        provider: "codex".into(),
        model: thread["model"]
            .as_str()
            .unwrap_or("codex-default")
            .to_owned(),
        ..Default::default()
    };
    loop {
        let msg = rpc.next().await?;
        let p = &msg["params"];
        match msg["method"].as_str().unwrap_or("") {
            "item/agentMessage/delta" => {
                if let Some(d) = p["delta"].as_str() {
                    a.text.push_str(d);
                    emit(d.to_string())
                }
            }
            "thread/tokenUsage/updated" => {
                let u = &p["tokenUsage"]["total"];
                a.input = u["inputTokens"].as_i64();
                a.output = u["outputTokens"].as_i64()
            }
            "account/rateLimits/updated" => {
                let _ = limits(store, &p["rateLimits"]);
            }
            "item/completed" if p["item"]["type"] == "agentMessage" && a.text.is_empty() => {
                a.text = p["item"]["text"].as_str().unwrap_or_default().to_owned()
            }
            "error" if p["willRetry"] != true => return Err(failure(p)),
            "turn/completed" => {
                if p["turn"]["status"] == "completed" && !a.text.trim().is_empty() {
                    return Ok(a);
                }
                return Err(failure(p));
            }
            _ => {}
        }
        if a.text.len() > 4194304 {
            return Err(IO);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_visible_default_from_account() {
        let c = json!({"data":[{"model":"default","isDefault":true},{"model":"other"},{"model":"hidden","hidden":true,"isDefault":true}]});
        assert_eq!(preferred_model(&c), Ok("default"));
        assert_eq!(preferred_model(&json!({"data":[]})), Err(F::Unavailable));
    }
    #[tokio::test]
    #[ignore = "sends Hello with the local ChatGPT account"]
    async fn live_hello() {
        let store = std::sync::Mutex::new(crate::orchestrator::run::Engine {
            db: crate::db::open(std::path::Path::new(":memory:")).unwrap(),
            active: Default::default(),
            approvals: Default::default(),
        });
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(65),
            run(
                &store,
                &[],
                &Content {
                    text: "Hello".into(),
                    file: None,
                },
                |_| {},
            ),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(!result.text.trim().is_empty());
        eprintln!("Received {} characters", result.text.len());
    }
    #[test]
    fn child_does_not_inherit_secrets() {
        let cmd = command("codex.exe".into());
        let names: Vec<_> = cmd
            .as_std()
            .get_envs()
            .map(|(k, _)| k.to_string_lossy().to_string())
            .collect();
        for n in [
            "OPENAI_API_KEY",
            "ANTHROPIC_API_KEY",
            "AWS_SECRET_ACCESS_KEY",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "OPENAI_BASE_URL",
            "AZURE_OPENAI_ENDPOINT",
        ] {
            assert!(!names.iter().any(|k| k == n))
        }
        assert!(names
            .iter()
            .all(|k| ALLOW.contains(&k.as_str()) || k == "PATH"));
    }
    #[tokio::test]
    #[ignore = "requires local ChatGPT login; reads limits only"]
    async fn live_probe() {
        let store = std::sync::Mutex::new(crate::orchestrator::run::Engine {
            db: crate::db::open(std::path::Path::new(":memory:")).unwrap(),
            active: Default::default(),
            approvals: Default::default(),
        });
        let r = tokio::time::timeout(std::time::Duration::from_secs(25), probe(&store))
            .await
            .unwrap();
        assert!(r.is_ok() || matches!(r, Err(F::Quota(_))), "{r:?}");
        let mut rpc = Rpc::open().await.unwrap();
        let result = start_chat(&mut rpc).await;
        match result {
            Ok(thread) => assert!(thread["thread"]["id"].is_string()),
            Err(e) => panic!("{e:?}"),
        }
    }
}
