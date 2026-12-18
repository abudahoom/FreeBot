use crate::{
    db::{self, DB_ERR},
    mcp,
    orchestrator::run::Store,
    providers::catalog,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Agent {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub prompt: String,
    pub workspace: Option<String>,
    pub model: Option<String>,
}

pub fn get(c: &Connection, id: i64) -> Result<Agent, String> {
    c.query_row(
        "SELECT id,name,color,system_prompt,workspace_path,model_prefs_json FROM agents WHERE id=?",
        [id],
        |r| {
            Ok(Agent {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                prompt: r.get(3)?,
                workspace: r.get(4)?,
                model: serde_json::from_str(&r.get::<_, String>(5)?).ok(),
            })
        },
    )
    .map_err(|_| "Agent unavailable.".into())
}
pub fn for_thread(c: &Connection, t: i64) -> Result<Agent, String> {
    get(
        c,
        c.query_row("SELECT agent_id FROM threads WHERE id=?", [t], |r| r.get(0))
            .map_err(|_| DB_ERR)?,
    )
}
fn save(c: &Connection, mut a: Agent) -> Result<i64, String> {
    crate::orchestrator::tasks::guard(&a.prompt)?;
    crate::orchestrator::tasks::guard(&a.name)?;
    a.name = a.name.trim().into();
    if a.name.is_empty()
        || a.name.chars().count() > 32
        || a.name.chars().any(char::is_control)
        || a.prompt.len() > 4000
        || a.color.len() != 7
        || !a.color.starts_with('#')
        || !a.color[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("Check the agent name, instructions and color.".into());
    }
    if let Some(m) = &a.model {
        catalog::model(m)?;
    }
    if c.query_row(
        "SELECT EXISTS(SELECT 1 FROM agents WHERE name=? COLLATE NOCASE AND id!=?)",
        params![a.name, a.id],
        |r| r.get::<_, bool>(0),
    )
    .map_err(|_| DB_ERR)?
    {
        return Err("That name is already in use.".into());
    }
    let prefs = json!(a.model).to_string();
    if a.id == 0 {
        c.execute("INSERT INTO agents(name,color,system_prompt,model_prefs_json,effort) VALUES(?,?,?,?,'Auto')",params![a.name,a.color,a.prompt,prefs]).map_err(|_|DB_ERR)?;
        return Ok(c.last_insert_rowid());
    }
    get(c, a.id)?;
    c.execute(
        "UPDATE agents SET name=?,color=?,system_prompt=?,model_prefs_json=? WHERE id=?",
        params![a.name, a.color, a.prompt, prefs, a.id],
    )
    .map_err(|_| DB_ERR)?;
    Ok(a.id)
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Manage {
    List,
    Save {
        profile: Agent,
    },
    Start {
        agent: i64,
    },
    Folder {
        agent: i64,
        clear: bool,
    },
    Add {
        server: mcp::Config,
        token: String,
    },
    Refresh {
        server: i64,
    },
    Remove {
        server: i64,
    },
    Grant {
        agent: i64,
        server: i64,
        tool: String,
        allow: bool,
    },
    Review {
        call: i64,
        decision: String,
    },
    Executable,
}
pub fn snapshot(c: &Connection) -> Result<Value, String> {
    let mut stmt = c
        .prepare("SELECT id FROM agents ORDER BY id")
        .map_err(|_| DB_ERR)?;
    let people = stmt
        .query_map([], |r| r.get(0))
        .map_err(|_| DB_ERR)?
        .map(|id| get(c, id.map_err(|_| DB_ERR)?))
        .collect::<Result<Vec<_>, String>>()?;
    let mut q=c.prepare("SELECT id,agent,target,status,started,finished,digest IS NOT NULL FROM tool_calls ORDER BY status='unknown' DESC,id DESC LIMIT 100").map_err(|_|DB_ERR)?;
    let calls=q.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"agent":r.get::<_,i64>(1)?,"target":r.get::<_,String>(2)?,"status":r.get::<_,String>(3)?,"started":r.get::<_,i64>(4)?,"finished":r.get::<_,Option<i64>>(5)?,"undo":r.get::<_,bool>(6)?}))).map_err(|_|DB_ERR)?.collect::<Result<Vec<_>,_>>().map_err(|_|DB_ERR)?;
    Ok(json!({"agents":people,"servers":mcp::servers(c)?,"calls":calls}))
}
fn idle(
    store: &Store,
) -> Result<std::sync::MutexGuard<'_, crate::orchestrator::run::Engine>, String> {
    let s = store.lock().map_err(|_| DB_ERR)?;
    if !s.active.is_empty() {
        return Err("Stop active turns before changing access.".into());
    }
    Ok(s)
}
#[tauri::command]
pub async fn manage(store: State<'_, Store>, action: Manage) -> Result<Value, String> {
    match action {
        Manage::List => return snapshot(&store.lock().map_err(|_| DB_ERR)?.db),
        Manage::Start { agent } => {
            let mut s = store.lock().map_err(|_| DB_ERR)?;
            let a = get(&s.db, agent)?;
            let tx = s.db.transaction().map_err(|_| DB_ERR)?;
            let id = db::create(&tx).map_err(|_| DB_ERR)?;
            tx.execute(
                "UPDATE threads SET agent_id=? WHERE id=?",
                params![agent, id],
            )
            .map_err(|_| DB_ERR)?;
            if a.model.is_some() {
                db::change(&tx, id, db::Change::Model(a.model))?
            }
            tx.commit().map_err(|_| DB_ERR)?;
            return Ok(json!(id));
        }
        Manage::Save { profile } => return Ok(json!(save(&idle(&store)?.db, profile)?)),
        Manage::Executable => {
            return Ok(json!(rfd::AsyncFileDialog::new()
                .add_filter("Trusted executable", &["exe"])
                .pick_file()
                .await
                .map(|f| f.path().to_owned())))
        }
        Manage::Folder { agent, clear } => {
            let path = if clear {
                None
            } else {
                let Some(folder) = rfd::AsyncFileDialog::new().pick_folder().await else {
                    return Ok(Value::Null);
                };
                Some(crate::workspace::folder(folder.path())?)
            };
            idle(&store)?
                .db
                .execute(
                    "UPDATE agents SET workspace_path=? WHERE id=?",
                    params![path, agent],
                )
                .map_err(|_| DB_ERR)?;
        }
        Manage::Add { server, token } => {
            crate::orchestrator::tasks::guard(&json!(server).to_string())?;
            let tools = mcp::discover(&server, &token).await?;
            mcp::add(&mut idle(&store)?.db, server, tools, token)?;
        }
        Manage::Refresh { server } => {
            let config = mcp::config(&idle(&store)?.db, server)?;
            let tools = mcp::discover(&config, &mcp::token(server)?).await?;
            mcp::update(&mut idle(&store)?.db, server, tools)?;
        }
        Manage::Remove { server } => mcp::remove(&idle(&store)?.db, server)?,
        Manage::Grant {
            agent,
            server,
            tool,
            allow,
        } => mcp::grant(&idle(&store)?.db, agent, server, &tool, allow)?,
        Manage::Review { call, decision } => {
            crate::workspace::review(&idle(&store)?.db, call, &decision)?
        }
    }
    Ok(Value::Null)
}
#[test]
fn profiles_do_not_accept_renderer_paths() {
    let c = db::open(std::path::Path::new(":memory:")).unwrap();
    let mut a = get(&c, 1).unwrap();
    a.id = 0;
    a.name = "Tester".into();
    a.workspace = Some("untrusted".into());
    a.model = Some("ollama/gemma3:latest".into());
    let b = get(&c, save(&c, a).unwrap()).unwrap();
    assert!(b.workspace.is_none());
    assert!(b.model.is_some());
}
