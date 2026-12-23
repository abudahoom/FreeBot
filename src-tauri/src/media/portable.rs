use super::{entry, err, Provider};
use crate::{
    db, mcp,
    orchestrator::{run::Store, tasks::protect},
    providers::vault,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use regex::Regex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io::Write, path::Path, sync::LazyLock};
use zeroize::Zeroizing;

static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
    r"(?is)-----BEGIN [^-]{0,48}PRIVATE KEY-----.*?(?:-----END [^-]{0,48}PRIVATE KEY-----|$)",
    r"(?i)\b(?:sk-[0-9a-z_-]{12,}|AIza[0-9a-z_-]{18,}|gh[pousr]_[0-9a-z]{20,}|github_pat_[0-9a-z_]{18,}|AKIA[0-9A-Z]{16})\b",
    r"\beyJ[A-Za-z0-9_-]{7,}\.[A-Za-z0-9_-]{7,}\.[A-Za-z0-9_-]{7,}\b",
    r#"(?i)(?:password|api[-_ ]?key|(?:access|refresh|id)[-_ ]?token|bearer|authorization|client[-_ ]?secret|secret[-_ ]?key|token)["']?[\s:=]+["']?[0-9a-z_/+.\-=]{12,}"#
].iter().map(|p|Regex::new(p).expect("valid credential detector")).collect()
});
fn known(c: &Connection) -> Result<Vec<Zeroizing<String>>, String> {
    let mut result = vec![];
    for p in ["opencode", "gemini", "claude"] {
        if let Some(k) = vault::read(&vault::for_provider(p)?)? {
            result.push(k)
        }
    }
    for p in [Provider::Cloudflare, Provider::Gemini, Provider::Openai] {
        if let Some(k) = vault::read(&entry(p)?)? {
            result.push(k)
        }
    }
    let mut query = c
        .prepare("SELECT id FROM mcp_servers WHERE json_extract(config,'$.transport')='https'")
        .map_err(err)?;
    for row in query.query_map([], |r| r.get::<_, i64>(0)).map_err(err)? {
        let key = mcp::token(row.map_err(err)?)?;
        if !key.is_empty() {
            result.push(key)
        }
    }
    Ok(result)
}
fn contains(text: &str, keys: &[Zeroizing<String>]) -> bool {
    keys.iter().any(|k| text.contains(k.as_str())) || PATTERNS.iter().any(|r| r.is_match(text))
}
pub fn secret_text(store: &Store, text: &str) -> Result<bool, String> {
    let c = &store.lock().map_err(|_| db::DB_ERR)?.db;
    Ok(contains(text, &known(c)?))
}
fn sanitize(v: &mut Value, secrets: &[Zeroizing<String>]) {
    match v {
        Value::String(s) => {
            for key in secrets {
                *s = s.replace(key.as_str(), "[redacted]")
            }
            for r in PATTERNS.iter() {
                *s = r.replace_all(s.as_str(), "[redacted]").into_owned()
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|v| sanitize(v, secrets)),
        Value::Object(a) => {
            for (name, value) in a {
                // This is an allowlisted snapshot with fixed keys only.
                if name != "png_base64" {
                    sanitize(value, secrets)
                }
            }
        }
        _ => {}
    }
}
fn archive(
    c: &Connection,
    include_private: bool,
    secrets: &[Zeroizing<String>],
) -> Result<Value, String> {
    let mut threads = Vec::new();
    for mut thread in db::list(c).map_err(err)? {
        if thread.private && !include_private {
            continue;
        }
        if !include_private {
            if thread.messages.iter().any(|m| m.private) {
                thread.title = "Thread with private messages".into()
            }
            thread.messages.retain(|m| !m.private);
        }
        threads.push(thread)
    }
    let bytes: i64 = c
        .query_row(
            "SELECT coalesce(sum(length(body)),0) FROM library WHERE private=0 OR ?1",
            [include_private],
            |r| r.get(0),
        )
        .map_err(err)?;
    if bytes > 80 * 1024 * 1024 {
        return Err(
            "This export exceeds 80 MiB. Save individual Library items or exclude private items."
                .into(),
        );
    }
    let mut q=c.prepare("SELECT id,thread_id,automation_id,kind,title,prompt,source,private,created,body FROM library
        WHERE private=0 OR ?1 ORDER BY id").map_err(err)?;
    let rows=q.query_map([include_private],|r|{
        let kind:String=r.get(3)?;
        let body:Vec<u8>=r.get(9)?;
        let payload=if kind=="image"{json!({"png_base64":STANDARD.encode(body)})}else{json!({"text":String::from_utf8_lossy(&body)})};
        Ok(json!({"id":r.get::<_,i64>(0)?,"thread":r.get::<_,Option<i64>>(1)?,"run":r.get::<_,Option<i64>>(2)?,
             "kind":kind,"title":r.get::<_,String>(4)?,"prompt":r.get::<_,String>(5)?,"source":r.get::<_,String>(6)?,
             "private":r.get::<_,bool>(7)?,"created":r.get::<_,i64>(8)?,"content":payload}))
    }).map_err(err)?.collect::<Result<Vec<_>,_>>().map_err(err)?;
    let mut profiles = c
        .prepare("SELECT id,name,color,system_prompt,model_prefs_json FROM agents ORDER BY id")
        .map_err(err)?;
    let profiles=profiles.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"color":r.get::<_,String>(2)?,
       "instructions":r.get::<_,String>(3)?,"model":r.get::<_,String>(4)?}))).map_err(err)?.collect::<Result<Vec<_>,_>>().map_err(err)?;
    let mut all_notes = notes(c)?;
    if !include_private {
        if let Some(v) = all_notes.as_array_mut() {
            v.retain(|n| n["private"] == false)
        }
    }
    // Scheduled prompts, workflow inputs, and outputs are local-only data.
    let mut schedule_data = Vec::<Value>::new();
    if include_private {
        for sql in [
            "SELECT config FROM schedules ORDER BY id",
            "SELECT graph FROM workflows ORDER BY id",
        ] {
            let mut q = c.prepare(sql).map_err(err)?;
            let values = q
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(err)?;
            schedule_data.push(json!(values
                .into_iter()
                .filter_map(|s| serde_json::from_str::<Value>(&s).ok())
                .collect::<Vec<_>>()));
        }
    }
    let mut result = json!({"format":"FreeBot export","version":1,"exported":db::now(),"threads":threads,"library":rows,"agents":profiles,
        "notes":all_notes,"schedules":schedule_data.first(),"workflows":schedule_data.get(1)});
    sanitize(&mut result, secrets);
    Ok(result)
}
pub async fn export(store: &Store, include_private: bool) -> Result<Value, String> {
    if include_private&&!super::confirm("Include private items?","This creates an unencrypted JSON file on this PC. It can include private chats, images and local workflow content.").await{
        return Ok(Value::Null)
    }
    let data = {
        let s = store.lock().map_err(|_| db::DB_ERR)?;
        let keys = known(&s.db)?;
        let packet = archive(&s.db, include_private, &keys)?;
        let data =
            serde_json::to_vec_pretty(&packet).map_err(|_| "Could not encode the export.")?;
        let encoded = String::from_utf8_lossy(&data);
        if keys.iter().any(|k| {
            encoded.contains(k.as_str()) || encoded.contains(&STANDARD.encode(k.as_bytes()))
        }) {
            return Err("A credential still matched the export. Nothing was written.".into());
        }
        data
    };
    save("FreeBot-export.json", &data, false).await
}
pub fn file_name(title: &str, ext: &str) -> String {
    let s: String = title
        .chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("FreeBot-{}.{}", s.trim_matches('-'), ext)
}
pub async fn save(name: &str, data: &[u8], reveal: bool) -> Result<Value, String> {
    let Some(path) = rfd::AsyncFileDialog::new()
        .set_file_name(name)
        .save_file()
        .await
    else {
        return Ok(Value::Null);
    };
    let path = path.path();
    let Some(dir) = path.parent() else {
        return Err("Choose a local folder.".into());
    };
    let replace = path.exists();
    if replace
        && !super::confirm(
            "Replace the existing file?",
            "Only the selected destination will be replaced.",
        )
        .await
    {
        return Ok(Value::Null);
    }
    let mut f = tempfile::NamedTempFile::new_in(dir).map_err(|_| "Cannot save to that folder.")?;
    f.write_all(data)
        .map_err(|_| "Could not write the selected file.")?;
    f.as_file()
        .sync_all()
        .map_err(|_| "Could not finish writing.")?;
    if replace {
        f.persist(path)
    } else {
        f.persist_noclobber(path)
    }
    .map_err(|_| "The destination changed or could not be saved.")?;
    if reveal {
        open_folder(path)?
    }
    Ok(json!(true))
}
fn open_folder(path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or("Folder unavailable.")?;
    let root = std::env::var_os("SystemRoot").ok_or("Explorer unavailable.")?;
    crate::providers::codex::isolated(std::path::PathBuf::from(root).join("explorer.exe"))
        .arg(parent)
        .kill_on_drop(false)
        .spawn()
        .map_err(|_| "Could not open File Explorer.")?;
    Ok(())
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub id: Option<i64>,
    pub agent: i64,
    pub kind: String,
    pub name: String,
    pub text: String,
    pub private: bool,
    pub enabled: bool,
}
pub fn notes(c: &Connection) -> Result<Value, String> {
    let mut q = c
        .prepare("SELECT id,agent,kind,name,text,private,enabled FROM prompt_notes ORDER BY id")
        .map_err(err)?;
    let rows = q
        .query_map([], |r| {
            Ok(Note {
                id: r.get(0)?,
                agent: r.get(1)?,
                kind: r.get(2)?,
                name: r.get(3)?,
                text: r.get(4)?,
                private: r.get(5)?,
                enabled: r.get(6)?,
            })
        })
        .map_err(err)?;
    Ok(json!(rows.collect::<Result<Vec<_>, _>>().map_err(err)?))
}
pub fn save_note(store: &Store, note: Note) -> Result<(), String> {
    if !matches!(note.kind.as_str(), "skill" | "memory")
        || note.name.trim().is_empty()
        || note.name.len() > 80
        || note.text.trim().is_empty()
        || note.text.len() > 2600
    {
        return Err("Use a name under 80 bytes and text under 2,600 bytes.".into());
    }
    protect(store, &note.name)?;
    protect(store, &note.text)?;
    if secret_text(store, &format!("{}\n{}", note.name, note.text))? {
        return Err("Remove credentials from the entry.".into());
    }
    let s = store.lock().map_err(|_| db::DB_ERR)?;
    crate::agents::get(&s.db, note.agent)?;
    let args = params![
        note.agent,
        note.kind,
        note.name,
        note.text,
        note.private,
        note.enabled,
        note.id
    ];
    if note.id.is_some() {
        if s.db.execute("UPDATE prompt_notes SET agent=?1,kind=?2,name=?3,text=?4,private=?5,enabled=?6 WHERE id=?7 AND (private=0 OR ?5=1)",args).map_err(err)?==0{
            return Err("A private entry cannot be made public. Create a new entry.".into())
        }
    } else {
        s.db.execute("INSERT INTO prompt_notes(agent,kind,name,text,private,enabled) VALUES(?1,?2,?3,?4,?5,?6)",params![note.agent,note.kind,note.name,note.text,note.private,note.enabled]).map_err(err)?;
    }
    Ok(())
}
pub fn context(c: &Connection, agent: i64, private: bool) -> Result<String, String> {
    let mut q=c.prepare("SELECT name,text FROM prompt_notes WHERE agent=?1 AND enabled=1 AND private=?2 ORDER BY id LIMIT 5").map_err(err)?;
    let entries = q
        .query_map(params![agent, private], |r| {
            Ok(format!(
                "{}: {}",
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?
            ))
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(entries.join("\n"))
}
pub fn logs(c: &Connection) -> Result<Value, String> {
    let mut q = c
        .prepare(
            "SELECT kind,status,when_at,thread_id FROM (
      SELECT 'Chat' AS kind,status,started_at AS when_at,thread_id FROM runs
      UNION ALL SELECT 'Automation',status,created,NULL FROM automation_runs
      UNION ALL SELECT 'Tool',status,started,NULL FROM tool_calls WHERE started IS NOT NULL
    ) ORDER BY when_at DESC LIMIT 100",
        )
        .map_err(err)?;
    let rows=q.query_map([],|r|Ok(json!({"kind":r.get::<_,String>(0)?,"status":r.get::<_,String>(1)?,"created":r.get::<_,i64>(2)?,"thread":r.get::<_,Option<i64>>(3)?}))).map_err(err)?;
    Ok(json!(rows.collect::<Result<Vec<_>, _>>().map_err(err)?))
}
#[test]
fn export_redacts_secrets_and_excludes_private() {
    let c = db::open(Path::new(":memory:")).unwrap();
    let a = "synthetic-provider-credential";
    let fake = format!("{}{}", "sk-", "x".repeat(28));
    c.execute(
        "UPDATE threads SET title=? WHERE id=1",
        [format!("{a} {fake}")],
    )
    .unwrap();
    c.execute("INSERT INTO library(thread_id,kind,title,body,private,created) VALUES(1,'document','private-marker',X'6162',1,1)",[]).unwrap();
    let all = archive(&c, true, &[Zeroizing::new(a.into())])
        .unwrap()
        .to_string();
    assert!(!all.contains(a) && !all.contains(&fake) && all.contains("private-marker"));
    let public = archive(&c, false, &[Zeroizing::new(a.into())])
        .unwrap()
        .to_string();
    assert!(!public.contains("private-marker"));
}
