use crate::{
    db::{self, DB_ERR},
    orchestrator::run::Store,
};
use reqwest::{Client, RequestBuilder};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::State;
use tokio::sync::Mutex;
use zeroize::Zeroizing;

const INVALID: &str = "This chat cannot be restored.";
const NETWORK: &str = "Could not reach FreeBot. Check your connection and try again.";
const EXPIRED: &str = "Sign in again to access saved chats.";
const LIMIT: usize = 1_500_000;
#[derive(Default)]
pub struct Account(Mutex<Option<Session>>);
struct Session {
    owner: String,
    refresh: Zeroizing<String>,
    expires: i64,
    credential: Zeroizing<String>,
    copies: HashMap<i64, String>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Options,
    Send { contact: String },
    Verify { contact: String, code: String },
    Logout,
    New,
    Save { id: i64 },
    List,
    Restore { key: String },
    Delete { key: String },
}
#[derive(Serialize, Deserialize)]
struct Turn {
    role: String,
    text: String,
    at: i64,
    model: String,
}
#[derive(Serialize, Deserialize)]
struct Chat {
    chat_id: String,
    title: String,
    updated: i64,
    turns: Vec<Turn>,
}
fn valid_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn snapshot(c: &Connection, id: i64, key: &str) -> Result<Option<Chat>, String> {
    let (title, updated, private): (String, i64, bool) = c
        .query_row(
            "SELECT title,updated_at,private FROM threads WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| DB_ERR)?;
    if private {
        return Ok(None);
    }
    let rows = db::history(c, id).map_err(|_| DB_ERR)?;
    if rows.is_empty() || rows.iter().any(|m| m.private || m.content.file.is_some()) {
        return Ok(None);
    }
    let turns = rows
        .into_iter()
        .map(|m| Turn {
            role: m.role,
            text: m.content.text,
            at: m.at,
            model: m.model,
        })
        .collect();
    Ok(Some(Chat {
        chat_id: key.into(),
        title,
        updated,
        turns,
    }))
}
fn restore(c: &mut Connection, chat: Chat) -> Result<i64, String> {
    if chat.turns.is_empty()
        || !chat.turns.len().is_multiple_of(2)
        || chat.title.trim().is_empty()
        || chat.title.chars().count() > 100
    {
        return Err(INVALID.into());
    }
    let tx = c.transaction().map_err(|_| DB_ERR)?;
    let id = db::create(&tx).map_err(|_| DB_ERR)?;
    tx.execute(
        "UPDATE threads SET title=? WHERE id=?",
        params![chat.title, id],
    )
    .map_err(|_| DB_ERR)?;
    for (seq, m) in chat.turns.into_iter().enumerate() {
        if m.role != if seq % 2 == 0 { "user" } else { "model" }
            || m.model.len() > 150
            || m.at <= 0
            || m.at > 8640000000000000
        {
            return Err(INVALID.into());
        }
        tx.execute("INSERT INTO messages(thread_id,seq,role,model,content_json,private,at) VALUES(?,?,?,?,?,0,?)",params![id,seq as i64,m.role,m.model,json!({"text":m.text,"file":null}).to_string(),m.at]).map_err(|_|DB_ERR)?;
    }
    tx.commit().map_err(|_| DB_ERR)?;
    Ok(id)
}
fn new_copy(store: &Store, session: &mut Session, chat: Option<Chat>) -> Result<Value, String> {
    let db = &mut store.lock().map_err(|_| DB_ERR)?.db;
    let key: String = db
        .query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))
        .map_err(|_| DB_ERR)?;
    let id = if let Some(saved) = chat {
        restore(db, saved)?
    } else {
        db::create(db).map_err(|_| DB_ERR)?
    };
    session.copies.insert(id, key);
    Ok(json!(id))
}
fn contact_kind(s: &str) -> Result<bool, String> {
    if s.starts_with('+')
        && (9..=16).contains(&s.len())
        && !s.starts_with("+0")
        && s[1..].bytes().all(|b| b.is_ascii_digit())
    {
        return Ok(true);
    }
    if s.len() <= 254
        && !s.contains(char::is_whitespace)
        && s.split_once('@').is_some_and(|(a, b)| {
            !a.is_empty()
                && !b.contains('@')
                && b.contains('.')
                && !b.starts_with('.')
                && !b.ends_with('.')
        })
    {
        return Ok(false);
    }
    Err("Use an email address or phone number with country code.".into())
}
async fn send(req: RequestBuilder) -> Result<reqwest::Response, String> {
    let res = req.send().await.map_err(|_| NETWORK)?;
    if res.status().is_success() {
        return Ok(res);
    }
    Err(match res.status().as_u16() {
        401 | 403 => EXPIRED,
        429 => "Too many attempts. Please wait before trying again.",
        400 | 422 => "Check your details or request a new code.",
        _ => "The service could not finish this request. Try again later.",
    }
    .into())
}
async fn read(req: RequestBuilder) -> Result<Value, String> {
    let mut res = send(req).await?;
    let mut buf = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| NETWORK)? {
        if buf.len() + chunk.len() > 3_000_000 {
            return Err("Response too large.".into());
        }
        buf.extend_from_slice(&chunk)
    }
    serde_json::from_slice(&buf).map_err(|_| "Invalid server response.".into())
}

const PROJECT: &str = match option_env!("FREEBOT_SUPABASE_REF") {
    Some(v) => v,
    None => "",
};
const KEY: &str = match option_env!("FREEBOT_PUBLISHABLE_KEY") {
    Some(v) => v,
    None => "",
};
fn configured() -> bool {
    PROJECT.len() == 20
        && PROJECT
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && KEY.starts_with("sb_publishable_")
}
fn email() -> bool {
    configured() && option_env!("FREEBOT_EMAIL_OTP") == Some("1")
}
fn sms() -> bool {
    configured() && option_env!("FREEBOT_SMS") == Some("1")
}
fn url(path: &str) -> String {
    format!("https://{PROJECT}.supabase.co/{path}")
}
fn login_body(contact: String, code: Option<String>) -> Result<(&'static str, Value), String> {
    let phone = contact_kind(&contact)?;
    if phone && !sms() {
        return Err("Text messages are unavailable. Try email.".into());
    }
    let mut body = if phone {
        json!({"phone":contact})
    } else {
        json!({"email":contact})
    };
    if let Some(v) = code {
        if !(6..=10).contains(&v.len()) || !v.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Enter the digits from your code.".into());
        }
        body["token"] = json!(v);
        body["type"] = json!(if phone { "sms" } else { "email" });
        Ok(("verify", body))
    } else {
        body["create_user"] = json!(true);
        if phone {
            body["channel"] = json!("sms")
        }
        Ok(("otp", body))
    }
}
async fn token(client: &Client, s: &mut Session) -> Result<Zeroizing<String>, String> {
    if s.expires < db::now() + 60000 {
        let data = read(
            client
                .post(url("auth/v1/token?grant_type=refresh_token"))
                .header("apikey", KEY)
                .json(&json!({"refresh_token":s.refresh.as_str()})),
        )
        .await?;
        let mut renewed = session(data)?;
        if renewed.owner != s.owner {
            return Err(EXPIRED.into());
        }
        std::mem::swap(&mut renewed.copies, &mut s.copies);
        *s = renewed;
    }
    Ok(s.credential.clone())
}
fn session(v: Value) -> Result<Session, String> {
    let field = |v: &Value| {
        v.as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .ok_or(EXPIRED)
    };
    Ok(Session {
        owner: field(&v["user"]["id"])?,
        credential: Zeroizing::new(field(&v["access_token"])?),
        refresh: Zeroizing::new(field(&v["refresh_token"])?),
        expires: db::now() + 1000 * v["expires_in"].as_i64().unwrap_or(3600).clamp(1, 86400),
        copies: Default::default(),
    })
}
#[tauri::command]
pub async fn account(
    state: State<'_, Account>,
    store: State<'_, Store>,
    action: Action,
) -> Result<Value, String> {
    let mut guard = state.0.lock().await;
    if matches!(action, Action::Options) {
        return Ok(json!({"email":email(),"phone":sms(),"signed":guard.is_some()}));
    }
    if !configured() {
        return Err("Account hosting is not connected in this build. Continue as guest.".into());
    }
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(18))
        .build()
        .map_err(|_| NETWORK)?;
    if matches!(action, Action::Logout) {
        if let Some(s) = guard.take() {
            let _ = send(
                client
                    .post(url("auth/v1/logout?scope=local"))
                    .header("apikey", KEY)
                    .bearer_auth(s.credential.as_str()),
            )
            .await;
        }
        return Ok(Value::Null);
    }
    if matches!(action, Action::Send { .. } | Action::Verify { .. }) {
        if guard.is_some() {
            return Err("Sign out before switching accounts.".into());
        }
        let (path, body) = match action {
            Action::Send { contact } => login_body(contact, None)?,
            Action::Verify { contact, code } => login_body(contact, Some(code))?,
            _ => unreachable!(),
        };
        if body.get("email").is_some() && !email() {
            return Err("Email codes are not enabled yet.".into());
        }
        let req = client
            .post(url(&format!("auth/v1/{path}")))
            .header("apikey", KEY)
            .json(&body);
        if path == "otp" {
            send(req).await?;
            return Ok(Value::Null);
        }
        *guard = Some(session(read(req).await?)?);
        return Ok(Value::Null);
    }
    let s = guard.as_mut().ok_or(EXPIRED)?;
    if matches!(action, Action::New) {
        return new_copy(&store, s, None);
    }
    let prepared = if let Action::Save { id } = action {
        let Some(key) = s.copies.get(&id) else {
            return Ok(json!("local"));
        };
        let chat = snapshot(&store.lock().map_err(|_| DB_ERR)?.db, id, key)?;
        let Some(chat) = chat else {
            return Ok(json!("local"));
        };
        Some(chat)
    } else {
        None
    };
    let bearer = token(&client, s).await?;
    let endpoint = url("rest/v1/freebot_chats");
    let auth = |req: RequestBuilder| req.header("apikey", KEY).bearer_auth(bearer.as_str());
    match action {
        Action::List => {
            read(auth(client.get(endpoint)).query(&[
                ("select", "chat_id,title,updated"),
                ("order", "updated.desc"),
                ("limit", "200"),
            ]))
            .await
        }
        Action::Save { .. } => {
            let chat = prepared.ok_or(INVALID)?;
            let mut body = serde_json::to_value(chat).map_err(|_| INVALID)?;
            body["owner_id"] = json!(s.owner);
            let raw = body.to_string();
            if raw.len() > LIMIT {
                return Err("This chat is too large to sync.".into());
            }
            if crate::media::secret_text(&store, &raw)? {
                return Err("Chat kept local because it may contain credentials.".into());
            }
            send(
                auth(client.post(endpoint))
                    .header("Prefer", "resolution=merge-duplicates,return=minimal")
                    .json(&body),
            )
            .await?;
            Ok(json!("saved"))
        }
        Action::Restore { key } if valid_id(&key) => {
            let mut data =
                read(auth(client.get(endpoint)).query(&[("chat_id", format!("eq.{key}"))])).await?;
            let chat: Chat = serde_json::from_value(data.get_mut(0).ok_or(INVALID)?.take())
                .map_err(|_| INVALID)?;
            if chat.chat_id != key {
                return Err(INVALID.into());
            }
            new_copy(&store, s, Some(chat))
        }
        Action::Delete { key } if valid_id(&key) => {
            send(auth(client.delete(endpoint)).query(&[("chat_id", format!("eq.{key}"))])).await?;
            s.copies.retain(|_, v| v != &key);
            Ok(Value::Null)
        }
        _ => Err("Invalid account action.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "read-only checks against the configured Supabase project"]
    async fn hosted_guest_denied() {
        assert!(configured());
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap();
        let settings = read(client.get(url("auth/v1/settings")).header("apikey", KEY))
            .await
            .unwrap();
        assert_eq!(settings["external"]["anonymous_users"], false);
        if sms() {
            assert_eq!(settings["external"]["phone"], true)
        }
        if email() {
            assert_eq!(settings["external"]["email"], true)
        }
        let response = client
            .get(url("rest/v1/freebot_chats?select=chat_id&limit=1"))
            .header("apikey", KEY)
            .send()
            .await
            .unwrap();
        assert!(matches!(response.status().as_u16(), 401 | 403));
        assert_eq!(response.json::<Value>().await.unwrap()["code"], "42501");
    }
    #[test]
    fn codes_and_addresses() {
        assert_eq!(contact_kind("+12025550123"), Ok(true));
        assert!(contact_kind("555").is_err());
        assert!(contact_kind("x@@example.com").is_err());
        let (path, body) = login_body("demo@example.com".into(), Some("012345".into())).unwrap();
        assert_eq!(path, "verify");
        assert_eq!(
            body,
            json!({"email":"demo@example.com","type":"email","token":"012345"})
        );
        assert!(login_body("demo@example.com".into(), Some("invalid".into())).is_err());
        assert!(session(json!({"access_token":"missing user"})).is_err());
    }
    #[test]
    fn local_only_and_restore() {
        let mut c = db::open(std::path::Path::new(":memory:")).unwrap();
        let id = db::create(&c).unwrap();
        let key = "a".repeat(32);
        assert!(snapshot(&c, id, &key).unwrap().is_none());
        for (i, role) in ["user", "model"].into_iter().enumerate() {
            c.execute("INSERT INTO messages(thread_id,seq,role,model,content_json,private,at) VALUES(?,?,?,'big-pickle',?,0,1)",params![id,i as i64,role,json!({"text":"hello"}).to_string()]).unwrap();
        }
        let chat = snapshot(&c, id, &key).unwrap().unwrap();
        let new_id = restore(&mut c, chat).unwrap();
        assert_ne!(id, new_id);
        assert_eq!(db::history(&c, new_id).unwrap().len(), 2);
        c.execute(
            "UPDATE messages SET private=1 WHERE thread_id=? AND seq=0",
            [id],
        )
        .unwrap();
        assert!(snapshot(&c, id, &key).unwrap().is_none());
        c.execute(
            "UPDATE messages SET private=0, content_json=? WHERE thread_id=?",
            params![
                json!({"text":"hello","file":{"name":"test","text":"secret"}}).to_string(),
                id
            ],
        )
        .unwrap();
        assert!(snapshot(&c, id, &key).unwrap().is_none());
        db::change(&c, new_id, db::Change::Private(true)).unwrap();
        assert!(snapshot(&c, new_id, &key).unwrap().is_none());
    }
}
