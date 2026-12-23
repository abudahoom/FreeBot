use crate::{
    db::{self, Attachment, Change, Content, Thread, DB_ERR},
    orchestrator::run::{self, Store},
    providers::{
        catalog::{self, Route, Sample, Setting},
        codex, http, vault,
    },
};
use serde::Deserialize;
use std::io::Read;
use tauri::{ipc::Channel, State};
use zeroize::Zeroizing;

#[tauri::command]
pub async fn threads(store: State<'_, Store>) -> Result<Vec<Thread>, String> {
    db::list(&store.lock().map_err(|_| DB_ERR)?.db).map_err(|_| DB_ERR.into())
}
#[tauri::command]
pub async fn create_thread(store: State<'_, Store>) -> Result<i64, String> {
    db::create(&store.lock().map_err(|_| DB_ERR)?.db).map_err(|_| DB_ERR.into())
}
#[tauri::command]
pub async fn change_thread(
    store: State<'_, Store>,
    media: State<'_, crate::media::Media>,
    id: i64,
    change: Change,
) -> Result<(), String> {
    let _image_lock = if matches!(
        change,
        Change::Delete | Change::Private(_) | Change::Model(_)
    ) {
        Some(media.ensure_idle(id)?)
    } else {
        None
    };
    let state = store.lock().map_err(|_| DB_ERR)?;
    if state.active.contains_key(&id)
        && matches!(
            change,
            Change::Delete | Change::Private(_) | Change::Model(_)
        )
    {
        return Err("Stop the current turn first.".into());
    }
    db::change(&state.db, id, change)
}
#[tauri::command]
pub async fn pick_text() -> Result<Option<Attachment>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter(
            "Plain text up to 128 KB",
            &["txt", "md", "json", "csv", "rs", "js", "ts", "py", "log"],
        )
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let mut text = String::new();
    std::fs::File::open(file.path())
        .map_err(|_| "Could not open the selected file.")?
        .take(131073)
        .read_to_string(&mut text)
        .map_err(|_| "Choose a UTF-8 text file.")?;
    if text.len() > 131072 || text.contains('\0') {
        return Err("Choose a plain text file up to 128 KB.".into());
    }
    crate::orchestrator::tasks::guard(&text)?;
    Ok(Some(Attachment {
        name: file.file_name(),
        text,
    }))
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyAction {
    Status,
    Save { key: String, free_project: bool },
    Test,
    Remove,
}
#[tauri::command]
pub async fn credential(
    store: State<'_, Store>,
    provider: String,
    action: KeyAction,
) -> Result<bool, String> {
    if !catalog::valid(&provider) {
        return Err("Unknown provider.".into());
    }
    if matches!(action, KeyAction::Test) {
        if provider == "ollama" {
            return routing(store.clone())
                .await?
                .iter()
                .any(|r| r.provider == "ollama" && r.ready)
                .then_some(true)
                .ok_or("Install this model in Ollama first.".into());
        }
        if provider == "codex" {
            tokio::time::timeout(std::time::Duration::from_secs(25), codex::probe(&store))
                .await
                .map_err(|_| "Codex timed out.")?
                .map_err(|e| e.message())?;
        } else {
            let all = routing(store.clone()).await?;
            let target = all
                .iter()
                .find(|r| r.provider == provider)
                .ok_or("Unknown provider")?;
            http::probe(catalog::model(&target.model)?).await?;
        }
        return Ok(true);
    }
    let entry = vault::for_provider(&provider)?;
    match action {
        KeyAction::Status => Ok(vault::read(&entry)?.is_some()),
        KeyAction::Save { key, free_project } => {
            let key = Zeroizing::new(key);
            if provider == "gemini" && !free_project {
                return Err("Use a project with billing disabled.".into());
            }
            vault::save(&entry, key.trim())?;
            store
                .lock()
                .map_err(|_| DB_ERR)?
                .db
                .execute(
                    "UPDATE providers SET cooldown_until=NULL WHERE id=?",
                    [provider],
                )
                .map_err(|_| DB_ERR)?;
            Ok(true)
        }
        KeyAction::Test => unreachable!(),
        KeyAction::Remove => {
            vault::remove(&entry)?;
            if provider == "opencode" {
                store
                    .lock()
                    .map_err(|_| DB_ERR)?
                    .db
                    .execute(
                        "UPDATE providers SET cooldown_until=NULL WHERE id='opencode'",
                        [],
                    )
                    .map_err(|_| DB_ERR)?;
            }
            Ok(false)
        }
    }
}
#[tauri::command]
pub async fn send_turn(
    store: State<'_, Store>,
    id: i64,
    input: Content,
    task: Option<crate::orchestrator::tasks::Task>,
    stream: Channel<run::Event>,
) -> Result<(), String> {
    run::with_task(&store, id, input, task, |s| {
        let _ = stream.send(s);
    })
    .await
}
#[tauri::command]
pub async fn stop_turn(store: State<'_, Store>, id: i64) -> Result<(), String> {
    if let Some(token) = store.lock().map_err(|_| DB_ERR)?.active.get(&id) {
        token.cancel()
    }
    Ok(())
}

#[tauri::command]
pub async fn routing(store: State<'_, Store>) -> Result<Vec<Route>, String> {
    catalog::routes(&store.lock().map_err(|_| DB_ERR)?.db)
}
#[tauri::command]
pub async fn configure(store: State<'_, Store>, settings: Vec<Setting>) -> Result<(), String> {
    let mut s = store.lock().map_err(|_| DB_ERR)?;
    if !s.active.is_empty() {
        return Err("Wait for active replies before changing the fallback order.".into());
    }
    catalog::save(&mut s.db, settings)
}
#[tauri::command]
pub async fn decide(store: State<'_, Store>, run: i64, allow: bool) -> Result<(), String> {
    store
        .lock()
        .map_err(|_| DB_ERR)?
        .approvals
        .remove(&run)
        .ok_or("Approval expired.")?
        .send(allow)
        .map_err(|_| "Approval expired.".into())
}
#[tauri::command]
pub async fn usage(store: State<'_, Store>) -> Result<Vec<Sample>, String> {
    catalog::usage(&store.lock().map_err(|_| DB_ERR)?.db)
}
