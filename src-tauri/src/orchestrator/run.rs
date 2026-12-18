use crate::{
    db::{self, Content, Message, DB_ERR},
    providers::{catalog, codex, http, ollama, vault, Answer, Failure},
};
use rusqlite::Connection;
use std::{collections::HashMap, sync::Mutex};
use tokio_util::sync::CancellationToken;
pub struct Engine {
    pub db: Connection,
    pub approvals: HashMap<i64, tokio::sync::oneshot::Sender<bool>>,
    pub active: HashMap<i64, CancellationToken>,
}
pub type Store = Mutex<Engine>;
impl Engine {
    pub fn start(
        &mut self,
        id: i64,
        input: &Content,
    ) -> Result<(i64, Vec<Message>, CancellationToken), String> {
        input.validate()?;
        if self.active.contains_key(&id) {
            return Err("This thread is busy.".into());
        }
        if self.active.len() >= 3 {
            return Err("Three threads are active. Wait for one to finish.".into());
        }
        let (run, history) = db::begin(&self.db, id)?;
        let token = CancellationToken::new();
        self.active.insert(id, token.clone());
        Ok((run, history, token))
    }
}
use super::{
    fallback::{self, Action},
    privacy::allow_cloud,
};
use rusqlite::params;
use std::time::Duration;
#[derive(Clone, serde::Serialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Delta { text: String },
    Status { text: String },
    Approval { run: i64 },
    Permission { run: i64, detail: String },
    Working { text: String },
    Waiting { text: String },
    Clear,
}
async fn approve(store: &Store, run: i64, emit: &mut impl FnMut(Event)) -> Result<(), String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    store.lock().map_err(|_| DB_ERR)?.approvals.insert(run, tx);
    emit(Event::Approval { run });
    match tokio::time::timeout(Duration::from_secs(180), rx).await {
        Ok(Ok(true)) => Ok(()),
        _ => Err("Stopped. Paid request denied or expired. Nothing was sent to Anthropic.".into()),
    }
}
fn cooldown_message(route: &catalog::Route, end: i64) -> String {
    let minutes = ((end - db::now()).max(1) + 59_999) / 60_000;
    let provider = match route.provider.as_str() {
        "opencode" if !route.key => {
            "OpenCode has limited anonymous access. This can happen on the first message."
        }
        "opencode" => "OpenCode has limited this connection.",
        "codex" => "ChatGPT has reached a plan limit.",
        "gemini" => "Gemini has limited this project.",
        _ => "Anthropic has limited this connection.",
    };
    format!("Rate limited. {provider} Try again in {minutes} min or open Providers to switch.")
}
#[test]
fn anonymous_cooldown_identifies_the_service() {
    let route = catalog::Route {
        provider: "opencode".into(),
        ..Default::default()
    };
    let msg = cooldown_message(&route, db::now() + 119000);
    assert!(msg.contains("anonymous") && msg.contains("2 min") && msg.contains("Providers"));
}
pub(super) async fn route(
    store: &Store,
    id: i64,
    run: i64,
    history: &[Message],
    input: &Content,
    agent: &crate::agents::Agent,
    mut emit: impl FnMut(Event),
) -> Result<Answer, String> {
    let plan = fallback::load(&store.lock().map_err(|_| DB_ERR)?.db, id, agent)?;
    let payload = http::transcript(history, input);
    for provider in ["opencode", "gemini", "claude"] {
        if let Some(key) = vault::read(&vault::for_provider(provider)?)? {
            if payload.iter().any(|v| {
                v["content"]
                    .as_str()
                    .is_some_and(|s| s.contains(key.as_str()))
            }) {
                return Err("Remove the API key from your message or attachment.".into());
            }
        }
    }
    let mut notice = String::new();
    let mut last_error = String::new();
    let mut skipped = String::new();
    for r in plan {
        let m = catalog::model(&r.model)?;
        let paid = m.provider == "claude";
        if r.cooldown > db::now() {
            if skipped.is_empty() {
                skipped = cooldown_message(&r, r.cooldown);
            }
            notice = format!("{} is cooling down.", m.name);
            continue;
        }
        let mut retries = 0;
        loop {
            let(private,cooldown):(bool,i64)=store.lock().map_err(|_|DB_ERR)?.db.query_row("SELECT private,coalesce(cooldown_until,0) FROM threads,providers WHERE threads.id=? AND providers.id=?",params![id,m.provider],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|DB_ERR)?;
            if m.provider != "ollama" {
                allow_cloud(private)?;
            }
            if cooldown > db::now() {
                if skipped.is_empty() {
                    skipped = cooldown_message(&r, cooldown);
                }
                notice = format!("{} is cooling down.", m.name);
                break;
            }
            if paid {
                approve(store, run, &mut emit).await?;
            }
            let info = if notice.is_empty() {
                format!("Connecting to {}", m.name)
            } else {
                format!("{notice} Continuing on {}.", m.name)
            };
            emit(Event::Clear);
            emit(Event::Status { text: info.clone() });
            let delta = |text| emit(Event::Delta { text });
            let result = tokio::time::timeout(Duration::from_secs(210), async {
                if m.provider == "ollama" {
                    ollama::run(m, history, input, delta).await
                } else if m.provider == "codex" {
                    codex::run(store, history, input, delta).await
                } else {
                    http::run(m, history, input, delta).await
                }
            })
            .await
            .unwrap_or(Err(Failure::Network));
            let ok = result.as_ref().ok();
            store.lock().map_err(|_|DB_ERR)?.db.execute("INSERT INTO usage_samples(agent_id,provider_id,run_id,model,tokens_in,tokens_out,status,at) VALUES(?,?,?,?,?,?,?,?)",params![agent.id,m.provider,run,ok.map_or(&m.id,|a|&a.model),ok.and_then(|a|a.input),ok.and_then(|a|a.output),if ok.is_some(){"done"}else{"failed"},db::now()]).map_err(|_|DB_ERR)?;
            match result {
                Ok(mut answer) => {
                    if !notice.is_empty() {
                        answer.notice = info
                    }
                    return Ok(answer);
                }
                Err(err) => {
                    last_error = format!("{} ({})", err.message(), m.name);
                    match fallback::action(&err, retries, paid) {
                        Action::Wait(ms) => {
                            retries += 1;
                            emit(Event::Clear);
                            emit(Event::Status {
                                text: format!("{} · Retry {retries}/3 in {}s", m.name, ms / 1000),
                            });
                            tokio::time::sleep(Duration::from_millis(ms)).await;
                        }
                        Action::Switch(until) => {
                            if let Some(end) = until {
                                last_error = cooldown_message(&r, end);
                                store
                                    .lock()
                                    .map_err(|_| DB_ERR)?
                                    .db
                                    .execute(
                                        "UPDATE providers SET cooldown_until=? WHERE id=?",
                                        params![end, m.provider],
                                    )
                                    .map_err(|_| DB_ERR)?;
                            }
                            notice = format!(
                                "{} {}.",
                                m.name,
                                match err {
                                    Failure::Network => "could not connect",
                                    Failure::Unavailable => "is unavailable",
                                    _ => "limit reached",
                                }
                            );
                            break;
                        }
                        Action::Fail => return Err(last_error),
                    }
                }
            }
        }
    }
    Err(if last_error.is_empty() {
        skipped
    } else {
        last_error
    })
}
#[cfg(test)]
pub async fn chat(
    store: &Store,
    id: i64,
    input: Content,
    emit: impl FnMut(Event),
) -> Result<(), String> {
    with_task(store, id, input, None, emit).await
}
pub async fn with_task(
    store: &Store,
    id: i64,
    input: Content,
    task: Option<super::tasks::Task>,
    emit: impl FnMut(Event),
) -> Result<(), String> {
    let (run, history, token) = store.lock().map_err(|_| DB_ERR)?.start(id, &input)?;
    let mut result = tokio::select! {biased; _=token.cancelled()=>Err("Stopped. Your draft was kept.".into()),response=tokio::time::timeout(Duration::from_secs(480),super::tasks::execute(store,id,run,&history,&input,task,emit))=>response.unwrap_or_else(|_|Err("Turn timed out.".into()))};
    let mut state = store.lock().map_err(|_| DB_ERR)?;
    state.active.remove(&id);
    state.approvals.remove(&run);
    state.approvals.remove(&-run);
    state
        .db
        .execute(
            "UPDATE tool_calls SET status='denied',finished=? WHERE run=? AND status='pending'",
            params![db::now(), run],
        )
        .map_err(|_| DB_ERR)?;
    state
        .db
        .execute(
            "UPDATE tool_calls SET status='failed',finished=? WHERE run=? AND status='approved'",
            params![db::now(), run],
        )
        .map_err(|_| DB_ERR)?;
    if state
        .db
        .execute(
            "UPDATE tool_calls SET status='unknown',finished=? WHERE run=? AND status='started'",
            params![db::now(), run],
        )
        .map_err(|_| DB_ERR)?
        > 0
    {
        result = Err("Outcome unknown. Review the action in Activity before continuing.".into())
    }
    db::finish(&mut state.db, id, run, &input, &result).map_err(|_| DB_ERR)?;
    result.map(|_| ())
}
#[tokio::test]
async fn deny_means_no_paid_request() {
    let store = Mutex::new(Engine {
        db: db::open(std::path::Path::new(":memory:")).unwrap(),
        active: Default::default(),
        approvals: Default::default(),
    });
    let mut sent = false;
    let r = approve(&store, 12, &mut |event| {
        if let Event::Approval { run } = event {
            store
                .lock()
                .unwrap()
                .approvals
                .remove(&run)
                .unwrap()
                .send(false)
                .unwrap()
        }
    })
    .await;
    if r.is_ok() {
        sent = true
    }
    assert!(!sent)
}
