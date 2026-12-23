mod image;
#[cfg(test)]
mod integration;
mod portable;
pub(crate) use portable::context as notes_context;
pub(crate) use portable::secret_text;

use crate::{
    db::{self, DB_ERR},
    orchestrator::{run::Store, tasks::protect},
    providers::vault,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::State;
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Cloudflare,
    Comfy,
    Gemini,
    Openai,
}
impl Provider {
    fn name(self) -> &'static str {
        match self {
            Self::Cloudflare => "Cloudflare Workers AI",
            Self::Comfy => "Local ComfyUI",
            Self::Gemini => "Gemini Nano Banana",
            Self::Openai => "OpenAI Images",
        }
    }
}
pub(super) fn entry(p: Provider) -> Result<keyring::Entry, String> {
    let name = match p {
        Provider::Cloudflare => "Image Cloudflare",
        Provider::Gemini => "Image Gemini",
        Provider::Openai => "Image OpenAI",
        Provider::Comfy => return Err("The local provider uses no token.".into()),
    };
    keyring::Entry::new("FreeBot", name)
        .map_err(|_| "Windows Credential Manager is unavailable.".into())
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    cloudflare_account: String,
    cloudflare_free: bool,
    checkpoint: String,
    theme: String,
}
#[derive(Default)]
pub struct Media(Mutex<Option<(i64, CancellationToken)>>);
impl Media {
    pub fn ensure_idle(
        &self,
        thread: i64,
    ) -> Result<std::sync::MutexGuard<'_, Option<(i64, CancellationToken)>>, String> {
        let lock = self.0.lock().map_err(|_| DB_ERR)?;
        if lock.as_ref().is_some_and(|(id, _)| *id == thread) {
            return Err("Stop the image request before changing this thread.".into());
        }
        Ok(lock)
    }
}
fn err(_: rusqlite::Error) -> String {
    DB_ERR.into()
}
fn settings(c: &Connection) -> Result<Settings, String> {
    let s: Option<String> = c
        .query_row(
            "SELECT value FROM app_settings WHERE key='media'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    s.map(|s| serde_json::from_str(&s).map_err(|_| DB_ERR.into()))
        .unwrap_or_else(|| Ok(Settings::default()))
}
fn privacy(c: &Connection, id: i64) -> Result<bool, String> {
    c.query_row("SELECT private FROM threads WHERE id=?", [id], |r| r.get(0))
        .map_err(|_| "Thread unavailable.".into())
}
fn allow_image(private: bool, p: Provider) -> Result<(), String> {
    if private && p != Provider::Comfy {
        return Err("Private threads can only use local ComfyUI. Nothing was sent.".into());
    }
    Ok(())
}
fn title(text: &str) -> String {
    text.trim()
        .lines()
        .next()
        .unwrap_or("Image")
        .chars()
        .take(78)
        .collect()
}
fn insert(
    c: &Connection,
    id: i64,
    p: Provider,
    prompt: &str,
    image: &[u8],
    private: bool,
) -> Result<i64, String> {
    let count = c
        .query_row(
            "SELECT coalesce(sum(length(body)),0) FROM library WHERE kind='image'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(err)?;
    if count.saturating_add(image.len() as i64) > 350 * 1024 * 1024 {
        return Err(
            "The image Library reached 350 MiB. Save and remove unused images first.".into(),
        );
    }
    c.execute("INSERT INTO library(thread_id,kind,title,prompt,source,body,private,created) VALUES(?,'image',?,?,?,?,?,?)",
       params![id,title(prompt),prompt,p.name(),image,private,db::now()]).map_err(err)?;
    let item = c.last_insert_rowid();
    c.execute("UPDATE threads SET updated_at=?2,title=CASE WHEN title='New thread' THEN ?3 ELSE title END WHERE id=?1",params![id,db::now(),title(prompt)]).map_err(err)?;
    Ok(item)
}
fn list(
    c: &Connection,
    thread: Option<i64>,
    query: &str,
    kind: &str,
    offset: u32,
) -> Result<Value, String> {
    let mut s=c.prepare("SELECT id,thread_id,automation_id,kind,title,prompt,source,private,created,length(body)
      FROM library WHERE (?1 IS NULL OR thread_id=?1) AND (?2='' OR instr(lower(title||' '||prompt||' '||source),lower(?2))>0)
      AND (?3='' OR kind=?3) ORDER BY created DESC,id DESC LIMIT 60 OFFSET ?4").map_err(err)?;
    let rows=s.query_map(params![thread,query,kind,offset],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"thread":r.get::<_,Option<i64>>(1)?,"run":r.get::<_,Option<i64>>(2)?,
      "kind":r.get::<_,String>(3)?,"title":r.get::<_,String>(4)?,"prompt":r.get::<_,String>(5)?,"source":r.get::<_,String>(6)?,"private":r.get::<_,bool>(7)?,
      "created":r.get::<_,i64>(8)?,"bytes":r.get::<_,i64>(9)?}))).map_err(err)?;
    Ok(json!(rows.collect::<Result<Vec<_>, _>>().map_err(err)?))
}
fn read(c: &Connection, id: i64) -> Result<(String, String, Vec<u8>), String> {
    c.query_row(
        "SELECT kind,title,body FROM library WHERE id=?",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(|_| "Library item unavailable.".into())
}
pub fn copy_report(c: &Connection, run: i64) -> Result<(), String> {
    c.execute(
        "INSERT OR IGNORE INTO library(automation_id,kind,title,source,body,private,created)
       SELECT id,'report',name,'Ollama',CAST(output AS BLOB),1,coalesce(ended,created)
       FROM automation_runs WHERE id=? AND output IS NOT NULL AND status='done'",
        [run],
    )
    .map_err(err)?;
    Ok(())
}
pub fn copy_document(c: &Connection, call: i64, text: &str) -> Result<(), String> {
    c.execute("INSERT INTO library(thread_id,call_id,kind,title,source,body,private,created)
      SELECT r.thread_id,t.id,'document',t.target,'Project file',?2,th.private,?3
       FROM tool_calls t JOIN runs r ON r.id=t.run JOIN threads th ON th.id=r.thread_id WHERE t.id=?1",
       params![call,text.as_bytes(),db::now()]).map_err(err)?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Settings,
    SaveSettings {
        settings: Settings,
    },
    Credential {
        provider: Provider,
        key: String,
    },
    ForgetCredential {
        provider: Provider,
    },
    Checkpoints,
    Generate {
        thread: i64,
        provider: Provider,
        prompt: String,
    },
    Stop {
        thread: i64,
    },
    List {
        thread: Option<i64>,
        query: String,
        filter: String,
        offset: u32,
    },
    Read {
        id: i64,
    },
    Save {
        id: i64,
        reveal: bool,
    },
    Remove {
        id: i64,
    },
    Export {
        include_private: bool,
    },
    Notes,
    SaveNote {
        note: portable::Note,
    },
    RemoveNote {
        id: i64,
    },
    Logs,
}
fn checked(s: &Settings) -> Result<(), String> {
    if !s.cloudflare_account.is_empty()
        && (s.cloudflare_account.len() != 32
            || !s.cloudflare_account.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("Use the 32-character Cloudflare account ID.".into());
    }
    if s.checkpoint.len() > 256
        || s.checkpoint.chars().any(char::is_control)
        || !matches!(s.theme.as_str(), "" | "graphite" | "midnight" | "contrast")
    {
        return Err("Check the checkpoint and theme.".into());
    }
    Ok(())
}
async fn confirm(title: &str, description: &str) -> bool {
    rfd::AsyncMessageDialog::new()
        .set_title(title)
        .set_description(description)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        .await
        == rfd::MessageDialogResult::Yes
}
async fn send_image(
    store: &Store,
    media: &Media,
    thread: i64,
    p: Provider,
    prompt: String,
) -> Result<Value, String> {
    if prompt.trim().is_empty() || prompt.chars().count() > 2048 || prompt.contains('\0') {
        return Err("Enter an image description of up to 2,048 characters.".into());
    }
    let (private, s, token) = {
        let mut busy = media.0.lock().map_err(|_| DB_ERR)?;
        let state = store.lock().map_err(|_| DB_ERR)?;
        let private = privacy(&state.db, thread)?;
        allow_image(private, p)?;
        if busy.is_some() || state.active.contains_key(&thread) {
            return Err("Wait for the current reply or image to finish.".into());
        }
        let s = settings(&state.db)?;
        if p == Provider::Cloudflare && s.cloudflare_account.is_empty() {
            return Err("Set your own Cloudflare account ID in Settings.".into());
        }
        let token = CancellationToken::new();
        *busy = Some((thread, token.clone()));
        (private, s, token)
    };
    let request = async {
        protect(store, &prompt)?;
        if portable::secret_text(store, &prompt)? {
            return Err("Remove credentials from the image description.".into());
        }
        let paid = matches!(p, Provider::Gemini | Provider::Openai)
            || (p == Provider::Cloudflare && !s.cloudflare_free);
        if paid
            && !confirm(
                "Approve one potentially paid image?",
                &format!(
                    "Send this request to {}? Provider charges may apply.\n\n{}",
                    p.name(),
                    prompt
                ),
            )
            .await
        {
            return Err("Image declined. Nothing was sent.".into());
        }
        {
            let st = store.lock().map_err(|_| DB_ERR)?;
            if privacy(&st.db, thread)? != private {
                return Err("Thread privacy changed. Review the request again.".into());
            }
        }
        let data = image::run(p, &s, &prompt).await?;
        let mut st = store.lock().map_err(|_| DB_ERR)?;
        if privacy(&st.db, thread)? != private {
            return Err("Thread privacy changed. Image was discarded.".into());
        }
        let tx = st.db.transaction().map_err(err)?;
        let id = insert(&tx, thread, p, &prompt, &data, private)?;
        tx.commit().map_err(err)?;
        Ok(json!(id))
    };
    let result = tokio::select! {biased;
        _=token.cancelled()=>Err("Stopped waiting for the image. A submitted provider job may still finish.".into()),
        response=tokio::time::timeout(std::time::Duration::from_secs(240),request)=>response.unwrap_or_else(|_|Err("Image request timed out. No fallback was sent.".into()))
    };
    *media.0.lock().map_err(|_| DB_ERR)? = None;
    result
}
#[tauri::command]
pub async fn media(
    store: State<'_, Store>,
    state: State<'_, Media>,
    action: Action,
) -> Result<Value, String> {
    match action {
        Action::Settings => {
            let config = settings(&store.lock().map_err(|_| DB_ERR)?.db)?;
            let has = |p| {
                entry(p)
                    .and_then(|x| vault::read(&x))
                    .is_ok_and(|k| k.is_some())
            };
            Ok(
                json!({"config":config,"credentials":{"cloudflare":has(Provider::Cloudflare),"gemini":has(Provider::Gemini),"openai":has(Provider::Openai)}}),
            )
        }
        Action::SaveSettings { settings: s } => {
            checked(&s)?;
            let db = &store.lock().map_err(|_| DB_ERR)?.db;
            db.execute(
                "INSERT OR REPLACE INTO app_settings VALUES('media',?)",
                [json!(s).to_string()],
            )
            .map_err(err)?;
            Ok(Value::Null)
        }
        Action::Credential { provider, key } => {
            vault::save(&entry(provider)?, Zeroizing::new(key).trim())?;
            Ok(Value::Null)
        }
        Action::ForgetCredential { provider } => {
            if confirm(
                "Disconnect image provider?",
                "This removes the saved token from FreeBot’s credentials on this PC.",
            )
            .await
            {
                vault::remove(&entry(provider)?)?;
            }
            Ok(Value::Null)
        }
        Action::Checkpoints => Ok(json!(image::checkpoints().await?)),
        Action::Generate {
            thread,
            provider,
            prompt,
        } => send_image(&store, &state, thread, provider, prompt).await,
        Action::Stop { thread } => {
            if let Some((id, token)) = &*state.0.lock().map_err(|_| DB_ERR)? {
                if thread == *id {
                    token.cancel()
                }
            }
            Ok(Value::Null)
        }
        Action::List {
            thread,
            query,
            filter,
            offset,
        } => list(
            &store.lock().map_err(|_| DB_ERR)?.db,
            thread,
            &query.chars().take(100).collect::<String>(),
            &filter,
            offset,
        ),
        Action::Read { id } => {
            let (kind, _, data) = read(&store.lock().map_err(|_| DB_ERR)?.db, id)?;
            Ok(if kind == "image" {
                json!({"url":format!("data:image/png;base64,{}",STANDARD.encode(data))})
            } else {
                json!({"text":String::from_utf8_lossy(&data)})
            })
        }
        Action::Save { id, reveal } => {
            let (kind, title, data) = read(&store.lock().map_err(|_| DB_ERR)?.db, id)?;
            let name = portable::file_name(&title, if kind == "image" { "png" } else { "md" });
            portable::save(&name, &data, reveal).await
        }
        Action::Remove { id } => {
            if confirm("Remove this Library item?","This removes the stored Library copy. Any file you already exported or wrote into a project folder is kept.").await {
                store.lock().map_err(|_|DB_ERR)?.db.execute("DELETE FROM library WHERE id=?",[id]).map_err(err)?;
            }
            Ok(Value::Null)
        }
        Action::Export { include_private } => portable::export(&store, include_private).await,
        Action::Notes => portable::notes(&store.lock().map_err(|_| DB_ERR)?.db),
        Action::SaveNote { note } => {
            portable::save_note(&store, note)?;
            Ok(Value::Null)
        }
        Action::RemoveNote { id } => {
            if confirm(
                "Remove this entry?",
                "The selected skill or memory will be removed from FreeBot.",
            )
            .await
            {
                store
                    .lock()
                    .map_err(|_| DB_ERR)?
                    .db
                    .execute("DELETE FROM prompt_notes WHERE id=?", [id])
                    .map_err(err)?;
            }
            Ok(Value::Null)
        }
        Action::Logs => portable::logs(&store.lock().map_err(|_| DB_ERR)?.db),
    }
}
#[test]
fn private_gate_and_thread_cascade() {
    assert!(allow_image(true, Provider::Cloudflare).is_err());
    assert!(allow_image(true, Provider::Openai).is_err());
    assert!(allow_image(true, Provider::Gemini).is_err());
    assert!(allow_image(true, Provider::Comfy).is_ok());
    let c = db::open(std::path::Path::new(":memory:")).unwrap();
    insert(&c, 1, Provider::Comfy, "Make a sword icon", b"image", true).unwrap();
    assert_eq!(
        list(&c, Some(1), "sword", "image", 0).unwrap()[0]["private"],
        true
    );
    db::change(&c, 1, db::Change::Delete).unwrap();
    assert_eq!(list(&c, None, "", "", 0).unwrap(), json!([]));
}
