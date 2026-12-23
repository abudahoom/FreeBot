use crate::orchestrator::privacy::PAUSE;
use crate::providers::{catalog, Answer};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
pub const DB_ERR: &str = "Could not access local chat history.";
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub name: String,
    pub text: String,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Content {
    pub text: String,
    pub file: Option<Attachment>,
}
impl Content {
    pub fn validate(&self) -> Result<(), String> {
        if self.text.len() > 64000 || (self.text.trim().is_empty() && self.file.is_none()) {
            return Err("Write a message under 64 KB.".into());
        }
        if let Some(f) = &self.file {
            if f.text.len() > 131072
                || f.name.len() > 255
                || f.name.is_empty()
                || f.name.contains(['\\', '/', '\n', '\r'])
                || f.text.contains('\0')
            {
                return Err("Choose a plain text file up to 128 KB.".into());
            }
        }
        Ok(())
    }
}
#[derive(Serialize, Debug)]
pub struct Message {
    pub role: String,
    #[serde(flatten)]
    pub content: Content,
    pub at: i64,
    pub model: String,
    pub agent: Option<i64>,
    pub private: bool,
    pub notice: Option<String>,
}
#[derive(Serialize, Debug)]
pub struct Thread {
    pub id: i64,
    pub title: String,
    pub private: bool,
    pub agent: i64,
    pub pinned: bool,
    pub unread: bool,
    pub updated: i64,
    pub messages: Vec<Message>,
    pub model: Option<String>,
}
pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(include_str!("../../migrations/001.sql"))?;
    db.execute_batch(include_str!("../../migrations/002.sql"))?;
    db.execute_batch(include_str!("../../migrations/003.sql"))?;
    db.execute_batch(include_str!("../../migrations/004.sql"))?;
    db.execute_batch(include_str!("../../migrations/005.sql"))?;
    db.execute_batch(include_str!("../../migrations/006.sql"))?;
    db.execute(
        "UPDATE runs SET status='interrupted',ended_at=? WHERE status='running'",
        [now()],
    )?;
    if db.query_row("SELECT count(*) FROM threads", [], |r| r.get::<_, i64>(0))? == 0 {
        create(&db)?;
    }
    Ok(db)
}
pub fn create(db: &Connection) -> rusqlite::Result<i64> {
    db.execute(
        "INSERT INTO threads(title,created_at,updated_at) VALUES('New thread',?1,?1)",
        [now()],
    )?;
    Ok(db.last_insert_rowid())
}
pub(crate) fn history(db: &Connection, id: i64) -> rusqlite::Result<Vec<Message>> {
    let mut q =
        db.prepare("SELECT role,content_json,at,model,(SELECT notice FROM switches WHERE message_id=messages.id),(SELECT agent FROM agent_replies WHERE message=messages.id),private FROM messages WHERE thread_id=? ORDER BY seq")?;
    let rows = q.query_map([id], |r| {
        let raw: String = r.get(1)?;
        let content = serde_json::from_str(&raw).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
        })?;
        Ok(Message {
            role: r.get(0)?,
            content,
            at: r.get(2)?,
            model: r.get(3)?,
            notice: r.get(4)?,
            agent: r.get(5)?,
            private: r.get(6)?,
        })
    })?;
    rows.collect()
}
pub fn list(db: &Connection) -> rusqlite::Result<Vec<Thread>> {
    let mut q=db.prepare("SELECT id,title,private,pinned,unread,updated_at,(SELECT model FROM preferences WHERE thread_id=threads.id),agent_id FROM threads ORDER BY pinned DESC,updated_at DESC,id DESC")?;
    let rows = q.query_map([], |r| {
        let id = r.get(0)?;
        Ok(Thread {
            id,
            title: r.get(1)?,
            private: r.get(2)?,
            pinned: r.get(3)?,
            unread: r.get(4)?,
            updated: r.get(5)?,
            agent: r.get(7)?,
            model: r.get(6)?,
            messages: history(db, id)?,
        })
    })?;
    rows.collect()
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Model(Option<String>),
    Pin(bool),
    Private(bool),
    Read,
    Rename(String),
    Delete,
}
pub fn change(db: &Connection, id: i64, change: Change) -> Result<(), String> {
    if matches!(change, Change::Delete) && pending(db, id)? {
        return Err("Review the unfinished action before deleting this thread.".into());
    }
    let count = match change { Change::Model(choice)=>{if let Some(m)=&choice{catalog::model(m)?;}db.execute("INSERT INTO preferences(thread_id,model) VALUES(?,?) ON CONFLICT(thread_id) DO UPDATE SET model=excluded.model",params![id,choice])},
        Change::Pin(p) => db.execute("UPDATE threads SET pinned=? WHERE id=?", params![p, id]),
        Change::Private(p) => db.execute("UPDATE threads SET private=? WHERE id=?", params![p, id]),
        Change::Read => db.execute("UPDATE threads SET unread=0 WHERE id=?", [id]),
        Change::Rename(s) if !s.trim().is_empty() && s.chars().count() <= 80 => db.execute(
            "UPDATE threads SET title=? WHERE id=?",
            params![s.trim(), id],
        ),
        Change::Rename(_) => return Err("Choose a title from 1 to 80 characters.".into()),
        Change::Delete => db.execute("DELETE FROM threads WHERE id=?", [id]),
    }
    .map_err(|_| DB_ERR)?;
    if count != 1 {
        return Err("Thread not found.".into());
    }
    Ok(())
}
fn pending(db: &Connection, id: i64) -> Result<bool, String> {
    db.query_row("SELECT EXISTS(SELECT 1 FROM tool_calls t JOIN runs r ON r.id=t.run WHERE r.thread_id=? AND t.status IN ('unknown','started'))",[id],|r|r.get(0)).map_err(|_|DB_ERR.into())
}
pub fn begin(db: &Connection, id: i64) -> Result<(i64, Vec<Message>), String> {
    let private: bool = db
        .query_row("SELECT private FROM threads WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .map_err(|_| "Thread not found.")?;
    if pending(db, id)? {
        return Err("Review the unfinished action in Activity before continuing.".into());
    }
    if private
        && !db
            .query_row(
                "SELECT enabled FROM routes WHERE provider='ollama'",
                [],
                |r| r.get::<_, bool>(0),
            )
            .unwrap_or(false)
    {
        return Err(PAUSE.into());
    }
    let mut messages = history(db, id).map_err(|_| DB_ERR)?;
    if !private {
        messages.retain(|m| !m.private)
    }
    db.execute(
        "INSERT INTO runs(thread_id,status,started_at) VALUES(?,'running',?)",
        params![id, now()],
    )
    .map_err(|_| DB_ERR)?;
    Ok((db.last_insert_rowid(), messages))
}
pub fn finish(
    db: &mut Connection,
    id: i64,
    run: i64,
    input: &Content,
    result: &Result<Answer, String>,
) -> rusqlite::Result<()> {
    let tx = db.transaction()?;
    let end = now();
    match result {
        Ok(answer) => {
            let title: String = if input.text.trim().is_empty() {
                input
                    .file
                    .as_ref()
                    .map(|f| f.name.clone())
                    .unwrap_or_default()
            } else {
                input
                    .text
                    .trim()
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(58)
                    .collect()
            };
            let seq: i64 = tx.query_row(
                "SELECT COUNT(*) FROM messages WHERE thread_id=?",
                [id],
                |r| r.get(0),
            )?;
            let output = Content {
                text: answer.text.clone(),
                file: None,
            };
            for (i, (role, c)) in [("user", input), ("model", &output)]
                .into_iter()
                .enumerate()
            {
                tx.execute("INSERT INTO messages(thread_id,seq,role,provider_id,model,content_json,private,at) VALUES(?,?,?,?,?,?,(SELECT private FROM threads WHERE id=?1),?)",params![id,seq+i as i64,role,answer.provider,answer.model,serde_json::json!(c).to_string(),end])?;
                let message = tx.last_insert_rowid();
                if i == 1 {
                    tx.execute("INSERT INTO agent_replies(message,agent) SELECT ?,coalesce(?,agent_id) FROM threads WHERE id=?",params![message,answer.agent,id])?;
                }
                if i == 1 && !answer.notice.is_empty() {
                    tx.execute(
                        "INSERT INTO switches VALUES(?,?)",
                        params![message, answer.notice],
                    )?;
                }
            }
            tx.execute("UPDATE threads SET title=CASE WHEN ?=0 AND title='New thread' THEN ? ELSE title END,unread=1,updated_at=? WHERE id=?",params![seq,title,end,id])?;
            tx.execute(
                "UPDATE runs SET status='done',ended_at=? WHERE id=?",
                params![end, run],
            )?;
        }
        Err(error) => {
            tx.execute(
                "UPDATE runs SET status='failed',ended_at=?,error=? WHERE id=?",
                params![end, error, run],
            )?;
        }
    }
    tx.commit()
}
