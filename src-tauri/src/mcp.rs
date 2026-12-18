//! All server traffic stays behind this broker. No model or webview holds a connection.
use crate::{
    db::DB_ERR,
    providers::{codex, vault},
};
use rmcp::{
    model::CallToolRequestParams,
    service::RunningService,
    transport::{
        streamable_http_client::StreamableHttpClientTransportConfig, StreamableHttpClientTransport,
    },
    RoleClient, ServiceExt,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{path::Path, process::Stdio, time::Duration};
use zeroize::Zeroizing;

const FAILED: &str = "MCP connection failed. Check the trusted server and reconnect.";
const CHANGED: &str = "Tool definitions changed. Refresh the server and approve access again.";
const DENIED: &str = "This tool is not enabled for this agent.";
static EXCLUSIVE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub name: String,
    pub transport: String,
    pub endpoint: String,
    pub args: Vec<String>,
}
impl Config {
    fn valid(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.len() > 64
            || self.endpoint.len() > 1024
            || self.args.len() > 16
            || self.args.iter().any(|a| a.len() > 1024 || a.contains('\0'))
        {
            return Err("Check server name and arguments.".into());
        }
        match self.transport.as_str() {
            "stdio" => {
                let p = Path::new(&self.endpoint);
                if !p.is_absolute()
                    || !p.is_file()
                    || !self.endpoint.to_lowercase().ends_with(".exe")
                    || self.endpoint.starts_with(['\\', '/'])
                {
                    return Err("Select a trusted local Windows executable.".into());
                }
            }
            "https" => {
                let u =
                    http_client::Url::parse(&self.endpoint).map_err(|_| "Invalid HTTPS URL.")?;
                if u.scheme() != "https"
                    || u.host_str().is_none()
                    || u.query().is_some()
                    || u.fragment().is_some()
                    || !u.username().is_empty()
                    || u.password().is_some()
                    || !self.args.is_empty()
                {
                    return Err(
                        "Use an HTTPS endpoint without credentials, query parameters or fragments."
                            .into(),
                    );
                }
            }
            _ => return Err("Unknown transport.".into()),
        }
        Ok(())
    }
}
fn entry(id: i64) -> Result<keyring::Entry, String> {
    keyring::Entry::new("FreeBot", &format!("MCP-{id}"))
        .map_err(|_| "Windows credentials unavailable.".into())
}
pub fn token(id: i64) -> Result<Zeroizing<String>, String> {
    Ok(vault::read(&entry(id)?)?.unwrap_or_default())
}
type Client = RunningService<RoleClient, ()>;
struct Session {
    client: Client,
    _child: Option<tokio::process::Child>,
    _job: Option<std::os::windows::io::OwnedHandle>,
    _dir: Option<tempfile::TempDir>,
}
async fn open(cfg: &Config, key: &str) -> Result<Session, String> {
    cfg.valid()?;
    if cfg.transport == "stdio" {
        if !key.is_empty() {
            return Err("Tokens are only supported on HTTPS.".into());
        }
        let dir = tempfile::tempdir().map_err(|_| FAILED)?;
        let mut c = codex::isolated(cfg.endpoint.clone().into());
        let mut child = c
            .args(&cfg.args)
            .current_dir(dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FAILED)?;
        let job = codex::hold(&child).map_err(|_| FAILED)?;
        let client = ()
            .serve((
                child.stdout.take().ok_or(FAILED)?,
                child.stdin.take().ok_or(FAILED)?,
            ))
            .await
            .map_err(|_| FAILED)?;
        Ok(Session {
            client,
            _child: Some(child),
            _job: Some(job),
            _dir: Some(dir),
        })
    } else {
        let mut config = StreamableHttpClientTransportConfig::with_uri(cfg.endpoint.clone());
        if !key.is_empty() {
            config = config.auth_header(key)
        }
        let http = http_client::Client::builder()
            .redirect(http_client::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|_| FAILED)?;
        let client =
            ().serve(StreamableHttpClientTransport::with_client(http, config))
                .await
                .map_err(|_| FAILED)?;
        Ok(Session {
            client,
            _child: None,
            _job: None,
            _dir: None,
        })
    }
}
fn digest(v: &Value) -> String {
    format!("{:x}", Sha256::digest(v.to_string().as_bytes()))
}
async fn list(client: &Client) -> Result<Value, String> {
    let tools = client.list_all_tools().await.map_err(|_| FAILED)?;
    let value = json!(tools);
    let mut names = std::collections::HashSet::new();
    if tools.len() > 150
        || value.to_string().len() > 800_000
        || tools
            .iter()
            .any(|t| !names.insert(t.name.as_ref()) || t.name.is_empty() || t.name.len() > 128)
    {
        return Err("Tool list is too large or contains duplicate names.".into());
    }
    Ok(value)
}
pub async fn discover(cfg: &Config, key: &str) -> Result<Value, String> {
    tokio::time::timeout(Duration::from_secs(28), async {
        let _exclusive = EXCLUSIVE.lock().await;
        let s = open(cfg, key).await?;
        let tools = list(&s.client).await?;
        if !key.is_empty() && tools.to_string().contains(key) {
            return Err("Server echoed credentials.".into());
        }
        Ok(tools)
    })
    .await
    .map_err(|_| "Server timed out.")?
}
pub fn config(c: &Connection, id: i64) -> Result<Config, String> {
    let s: String = c
        .query_row("SELECT config FROM mcp_servers WHERE id=?", [id], |r| {
            r.get(0)
        })
        .map_err(|_| FAILED)?;
    serde_json::from_str(&s).map_err(|_| FAILED.into())
}
pub fn add(c: &mut Connection, cfg: Config, tools: Value, key: String) -> Result<(), String> {
    let key = Zeroizing::new(key);
    if !key.is_empty()
        && (tools.to_string().contains(key.as_str())
            || json!(cfg).to_string().contains(key.as_str()))
    {
        return Err("Remove the token from the server settings.".into());
    }
    let tx = c.transaction().map_err(|_| DB_ERR)?;
    tx.execute(
        "INSERT INTO mcp_servers(name,config,tools) VALUES(?,?,?)",
        params![cfg.name, json!(cfg).to_string(), tools.to_string()],
    )
    .map_err(|_| "Use a unique server name.")?;
    let id = tx.last_insert_rowid();
    if !key.is_empty() {
        vault::save(&entry(id)?, &key)?
    } else {
        vault::remove(&entry(id)?)?
    }
    tx.commit().map_err(|_| DB_ERR.into())
}
pub fn remove(c: &Connection, id: i64) -> Result<(), String> {
    vault::remove(&entry(id)?)?;
    c.execute("DELETE FROM mcp_servers WHERE id=?", [id])
        .map_err(|_| DB_ERR)?;
    Ok(())
}
fn definitions(c: &Connection, id: i64) -> Result<Value, String> {
    let s: String = c
        .query_row("SELECT tools FROM mcp_servers WHERE id=?", [id], |r| {
            r.get(0)
        })
        .map_err(|_| FAILED)?;
    serde_json::from_str(&s).map_err(|_| FAILED.into())
}
pub fn update(c: &mut Connection, id: i64, tools: Value) -> Result<(), String> {
    let tx = c.transaction().map_err(|_| DB_ERR)?;
    if definitions(&tx, id)? != tools {
        tx.execute("DELETE FROM agent_tools WHERE server=?", [id])
            .map_err(|_| DB_ERR)?;
        tx.execute(
            "UPDATE mcp_servers SET tools=? WHERE id=?",
            params![tools.to_string(), id],
        )
        .map_err(|_| DB_ERR)?;
    }
    tx.commit().map_err(|_| DB_ERR.into())
}
pub fn grant(
    c: &Connection,
    agent: i64,
    server: i64,
    tool: &str,
    allow: bool,
) -> Result<(), String> {
    let tools = definitions(c, server)?;
    let def = tools
        .as_array()
        .and_then(|ts| ts.iter().find(|t| t["name"] == tool))
        .ok_or(DENIED)?;
    if allow {
        c.execute(
            "INSERT OR REPLACE INTO agent_tools VALUES(?,?,?,?)",
            params![agent, server, tool, digest(def)],
        )
    } else {
        c.execute(
            "DELETE FROM agent_tools WHERE agent=? AND server=? AND tool=?",
            params![agent, server, tool],
        )
    }
    .map_err(|_| DB_ERR)?;
    Ok(())
}
pub fn servers(c: &Connection) -> Result<Vec<Value>, String> {
    let mut stmt = c
        .prepare("SELECT id FROM mcp_servers ORDER BY id")
        .map_err(|_| DB_ERR)?;
    let mut result = vec![];
    for id in stmt
        .query_map([], |r| r.get::<_, i64>(0))
        .map_err(|_| DB_ERR)?
    {
        let id = id.map_err(|_| DB_ERR)?;
        let cfg = config(c, id)?;
        let mut q = c
            .prepare("SELECT agent,tool FROM agent_tools WHERE server=?")
            .map_err(|_| DB_ERR)?;
        let grants = q
            .query_map([id], |r| {
                Ok(json!([r.get::<_, i64>(0)?, r.get::<_, String>(1)?]))
            })
            .map_err(|_| DB_ERR)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| DB_ERR)?;
        result.push(json!({"id":id,"name":cfg.name,"endpoint":cfg.endpoint,"transport":cfg.transport,"tools":definitions(c,id)?,"grants":grants}));
    }
    Ok(result)
}
pub fn prepare(
    c: &Connection,
    agent: i64,
    server: i64,
    tool: &str,
) -> Result<(Config, String, Value), String> {
    let hash: String = c
        .query_row(
            "SELECT hash FROM agent_tools WHERE agent=? AND server=? AND tool=?",
            params![agent, server, tool],
            |r| r.get(0),
        )
        .map_err(|_| DENIED)?;
    let defs = definitions(c, server)?;
    let def = defs
        .as_array()
        .and_then(|ts| ts.iter().find(|v| v["name"] == tool && digest(v) == hash))
        .ok_or(CHANGED)?;
    Ok((config(c, server)?, hash, def["inputSchema"].clone()))
}
pub async fn invoke(
    server: i64,
    cfg: &Config,
    tool: String,
    hash: String,
    args: Value,
    before_call: impl FnOnce() -> Result<(), String>,
) -> Result<String, String> {
    let _exclusive = EXCLUSIVE.lock().await;
    let key = if cfg.transport == "https" {
        token(server)?
    } else {
        Zeroizing::default()
    };
    let session = open(cfg, &key).await?;
    let live = list(&session.client).await?;
    if !live
        .as_array()
        .is_some_and(|a| a.iter().any(|v| v["name"] == tool && digest(v) == hash))
    {
        return Err(CHANGED.into());
    }
    let req = CallToolRequestParams::new(tool)
        .with_arguments(args.as_object().ok_or("Expected JSON object.")?.clone());
    before_call()?;
    let resp = session
        .client
        .call_tool(req)
        .await
        .map_err(|_| "Tool outcome unknown. Check the server before retrying.")?;
    let mut out = resp
        .content
        .iter()
        .filter_map(|x| x.as_text().map(|v| v.text.clone()))
        .collect::<Vec<_>>()
        .join("\n");
    if out.is_empty() {
        out = resp
            .structured_content
            .map(|x| x.to_string())
            .unwrap_or_else(|| "No text returned.".into())
    }
    if !key.is_empty() {
        out = out.replace(key.as_str(), "[removed]")
    }
    if resp.is_error == Some(true) {
        return Err("Server reported a tool error. Review before retrying.".into());
    }
    Ok(out.chars().take(24000).collect())
}
#[test]
fn definitions_invalidate_permission() {
    let mut c = crate::db::open(Path::new(":memory:")).unwrap();
    let cfg = json!({"name":"Blender","transport":"https","endpoint":"https://example.org/mcp","args":[]});
    c.execute(
        "INSERT INTO mcp_servers VALUES(1,'Blender',?,?)",
        params![
            cfg.to_string(),
            json!([{"name":"execute","inputSchema":{}}]).to_string()
        ],
    )
    .unwrap();
    assert!(prepare(&c, 1, 1, "execute").is_err());
    grant(&c, 1, 1, "execute", true).unwrap();
    assert!(prepare(&c, 1, 1, "execute").is_ok());
    assert!(prepare(&c, 2, 1, "execute").is_err());
    update(&mut c, 1, json!([{"name":"execute","description":"new"}])).unwrap();
    assert!(prepare(&c, 1, 1, "execute").is_err())
}
