mod graph;
use crate::{
    agents,
    db::{self, DB_ERR},
    orchestrator::{run::Store, tasks::guard},
    providers::{catalog, ollama},
};
use chrono::DateTime;
#[cfg(test)]
mod tests;
use croner::Cron;
use graph::{bounded_text, report_prompt, Step, Workflow};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Manager, State};
use tokio_util::sync::CancellationToken;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Snapshot,
    Calendar {
        from: i64,
        until: i64,
    },
    Preview {
        schedule: Schedule,
    },
    SaveSchedule {
        id: Option<i64>,
        schedule: Schedule,
    },
    RemoveSchedule {
        id: i64,
    },
    SaveWorkflow {
        id: Option<i64>,
        workflow: Workflow,
    },
    RunWorkflow {
        id: i64,
        prompt: String,
        limits: Limits,
    },
    Stop {
        id: i64,
    },
    Decide {
        id: i64,
        allow: bool,
    },
    Retry {
        id: i64,
    },
    Output {
        id: i64,
    },
}

fn snapshot(c: &Connection) -> Result<Value, String> {
    let mut schedules = c
        .prepare("SELECT id,config,next_at FROM schedules ORDER BY next_at IS NULL,next_at,id")
        .map_err(db_err)?;
    let values = schedules
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
            ))
        })
        .map_err(db_err)?;
    let mut scheduled = vec![];
    for row in values {
        let (id, cfg, next) = row.map_err(db_err)?;
        let config: Schedule = decode(&cfg)?;
        let future = next
            .map(|at| list_due(&config, at - 1).unwrap_or_default())
            .unwrap_or_default();
        scheduled.push(json!({"id":id,"config":config,"next":next,"future":future}))
    }
    let mut flows = c
        .prepare("SELECT id,graph FROM workflows ORDER BY name,id")
        .map_err(db_err)?;
    let mut workflows = vec![];
    for row in flows
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(db_err)?
    {
        let (id, graph) = row.map_err(db_err)?;
        workflows.push(json!({"id":id,"graph":decode::<Workflow>(&graph)?}));
    }
    let mut runs=c.prepare("SELECT id,schedule_id,workflow_id,name,scheduled,status,created,started,ended,node,error,tokens,output IS NOT NULL FROM automation_runs ORDER BY status IN ('queued','running','approval') DESC,id DESC LIMIT 100").map_err(db_err)?;
    let raw=runs.query_map([],|r|Ok(json!({
        "id":r.get::<_,i64>(0)?,"schedule":r.get::<_,Option<i64>>(1)?,"workflow":r.get::<_,Option<i64>>(2)?,
        "name":r.get::<_,String>(3)?,"scheduled":r.get::<_,bool>(4)?,"status":r.get::<_,String>(5)?,
        "created":r.get::<_,i64>(6)?,"started":r.get::<_,Option<i64>>(7)?,"ended":r.get::<_,Option<i64>>(8)?,
        "node":r.get::<_,Option<u32>>(9)?,"error":r.get::<_,Option<String>>(10)?,"tokens":r.get::<_,u32>(11)?,
        "output":r.get::<_,bool>(12)?
    }))).map_err(db_err)?.collect::<Result<Vec<_>,_>>().map_err(db_err)?;
    let today = db::now().div_euclid(86400000) * 86400000;
    let (calls, tokens) = c
        .query_row(
            "SELECT count(*),coalesce(sum(tokens_in+tokens_out),0) FROM usage_samples WHERE at>=?",
            [today],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        )
        .map_err(db_err)?;
    Ok(
        json!({"schedules":scheduled,"workflows":workflows,"runs":raw,"today":{"calls":calls,"tokens":tokens}}),
    )
}
fn exists_and_changed(count: usize) -> Result<(), String> {
    if count == 1 {
        Ok(())
    } else {
        Err("Item changed or is no longer active. Refresh and try again.".into())
    }
}
#[tauri::command]
pub async fn automate(
    store: State<'_, Store>,
    active: State<'_, Active>,
    action: Action,
) -> Result<Value, String> {
    if let Action::Stop { id } = action {
        let guard = active.lock().map_err(|_| DB_ERR)?;
        if let Some((current, token)) = &*guard {
            if *current == id {
                token.cancel();
                return Ok(Value::Null);
            }
        }
        let state = store.lock().map_err(|_| DB_ERR)?;
        exists_and_changed(state.db.execute("UPDATE automation_runs SET status='stopped',ended=? WHERE id=? AND status='queued'",params![db::now(),id]).map_err(db_err)?)?;
        return Ok(Value::Null);
    }
    let state = store.lock().map_err(|_| DB_ERR)?;
    let c = &state.db;
    let now = db::now();
    match action {
        Action::Snapshot => snapshot(c),
        Action::Calendar { from, until } => {
            if from < 0 || until <= from || until.saturating_sub(from) > 43 * 86400000 {
                return Err("Choose a calendar range up to six weeks.".into());
            }
            let mut query=c.prepare("SELECT id,config,next_at FROM schedules WHERE next_at<? ORDER BY next_at,id LIMIT 200").map_err(db_err)?;
            let rows = query
                .query_map([until], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_err)?;
            let mut result = vec![];
            for row in rows {
                let (id, config, next_at) = row.map_err(db_err)?;
                let config = decode::<Schedule>(&config)?;
                let mut after = from.max(next_at).saturating_sub(1);
                // A densely recurring schedule gets one card per day. The next
                // three exact firing times remain available in the editor.
                for _ in 0..42 {
                    let Some(time) = due(&config, after)? else {
                        break;
                    };
                    if time >= until {
                        break;
                    }
                    result.push(json!({"id":id,"time":time}));
                    after = time.saturating_add(86399999);
                }
            }
            Ok(json!(result))
        }
        Action::Preview { schedule } => Ok(json!(list_due(&schedule, now)?)),
        Action::SaveSchedule { id, schedule } => {
            bounded_text(&schedule.name, 80)?;
            if matches!(schedule.target, Target::Agent(_)) || !schedule.prompt.trim().is_empty() {
                bounded_text(&schedule.prompt, 4000)?;
            }
            schedule.limits.check()?;
            job(c, &schedule)?;
            let upcoming = due(&schedule, now)?;
            if upcoming.is_none() && schedule.enabled {
                return Err("Pick a future run time.".into());
            }
            let next = if schedule.enabled { upcoming } else { None };
            let cfg = encode(&schedule)?;
            if let Some(id) = id {
                exists_and_changed(
                    c.execute(
                        "UPDATE schedules SET config=?,next_at=? WHERE id=?",
                        params![cfg, next, id],
                    )
                    .map_err(db_err)?,
                )?;
                Ok(json!(id))
            } else {
                c.execute(
                    "INSERT INTO schedules(config,next_at) VALUES(?,?)",
                    params![cfg, next],
                )
                .map_err(db_err)?;
                Ok(json!(c.last_insert_rowid()))
            }
        }
        Action::RemoveSchedule { id } => {
            exists_and_changed(c.execute("DELETE FROM schedules WHERE id=? AND NOT EXISTS(SELECT 1 FROM automation_runs WHERE schedule_id=? AND status IN ('queued','running','approval'))",params![id,id]).map_err(db_err)?)?;
            Ok(Value::Null)
        }
        Action::SaveWorkflow { id, workflow } => {
            workflow.validate(c)?;
            let graph = encode(&workflow)?;
            if let Some(id) = id {
                exists_and_changed(
                    c.execute(
                        "UPDATE workflows SET name=?,graph=? WHERE id=?",
                        params![workflow.name, graph, id],
                    )
                    .map_err(db_err)?,
                )?;
                Ok(json!(id))
            } else {
                c.execute(
                    "INSERT INTO workflows(name,graph) VALUES(?,?)",
                    params![workflow.name, graph],
                )
                .map_err(db_err)?;
                Ok(json!(c.last_insert_rowid()))
            }
        }
        Action::RunWorkflow { id, prompt, limits } => {
            if !prompt.is_empty() {
                bounded_text(&prompt, 4000)?
            }
            limits.check()?;
            let wf = workflow(c, id)?;
            wf.validate(c)?;
            let title = wf.name.clone();
            Ok(json!(enqueue(
                c,
                None,
                Some(id),
                &title,
                &Job {
                    workflow: Some(wf),
                    agent: None,
                    prompt,
                    limits
                },
                false
            )?))
        }
        Action::Retry { id } => {
            let (schedule,workflow,name,body,scheduled):(Option<i64>,Option<i64>,String,String,bool)=c.query_row(
                "SELECT schedule_id,workflow_id,name,job,scheduled FROM automation_runs WHERE id=? AND status IN ('failed','interrupted')
                AND (schedule_id IS NULL OR NOT EXISTS(SELECT 1 FROM automation_runs AS active WHERE active.schedule_id=automation_runs.schedule_id AND active.status IN ('running','approval','queued')))",
                [id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(missing)?;
            Ok(json!(enqueue(
                c,
                schedule,
                workflow,
                &name,
                &decode(&body)?,
                scheduled
            )?))
        }
        Action::Decide { id, allow } => {
            exists_and_changed(c.execute("UPDATE automation_runs SET decision=? WHERE id=? AND status='approval' AND decision IS NULL AND scheduled=0",params![allow,id]).map_err(db_err)?)?;
            Ok(Value::Null)
        }
        Action::Output { id } => {
            let output: Option<String> = c
                .query_row("SELECT output FROM automation_runs WHERE id=?", [id], |r| {
                    r.get(0)
                })
                .map_err(missing)?;
            Ok(json!(output))
        }
        Action::Stop { .. } => unreachable!(),
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    name: String,
    #[serde(flatten)]
    target: Target,
    prompt: String,
    repeat: Repeat,
    timezone: String,
    catchup: bool,
    enabled: bool,
    limits: Limits,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "target", content = "target_id", rename_all = "snake_case")]
enum Target {
    Agent(i64),
    Workflow(i64),
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
enum Repeat {
    Once(i64),
    Cron(String),
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Limits {
    seconds: u64,
    tokens: u32,
}
impl Limits {
    fn check(self) -> Result<(), String> {
        if !(15..=600).contains(&self.seconds) || !(32..=4096).contains(&self.tokens) {
            return Err("Use 15–600 seconds and 32–4096 output tokens.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Job {
    workflow: Option<Workflow>,
    agent: Option<i64>,
    prompt: String,
    limits: Limits,
}
type Active = Mutex<Option<(i64, CancellationToken)>>;

fn encode<T: Serialize>(x: &T) -> Result<String, String> {
    serde_json::to_string(x).map_err(|_| DB_ERR.into())
}
fn decode<T: for<'a> Deserialize<'a>>(x: &str) -> Result<T, String> {
    serde_json::from_str(x).map_err(|_| DB_ERR.into())
}
fn db_err(_: rusqlite::Error) -> String {
    DB_ERR.into()
}
fn missing(_: rusqlite::Error) -> String {
    "Item no longer exists.".into()
}

fn due(config: &Schedule, after: i64) -> Result<Option<i64>, String> {
    let tz = config
        .timezone
        .parse::<chrono_tz::Tz>()
        .map_err(|_| "Use an IANA time zone, such as Asia/Riyadh.")?;
    match &config.repeat {
        Repeat::Once(ms) => {
            DateTime::from_timestamp_millis(*ms).ok_or("Invalid time.")?;
            Ok((*ms > after).then_some(*ms))
        }
        Repeat::Cron(expr) => {
            if expr.len() > 96 || expr.split_whitespace().count() != 5 {
                return Err("Use five cron fields (minute, hour, date, month, weekday).".into());
            }
            let cron = expr
                .parse::<Cron>()
                .map_err(|_| "Invalid cron expression.")?;
            let start = DateTime::from_timestamp_millis(after)
                .ok_or("Invalid time.")?
                .with_timezone(&tz);
            let next = cron
                .find_next_occurrence(&start, false)
                .map_err(|_| "No next occurrence for this expression.")?
                .timestamp_millis();
            if next <= after {
                return Err("Invalid next occurrence.".into());
            }
            Ok(Some(next))
        }
    }
}
fn list_due(config: &Schedule, start: i64) -> Result<Vec<i64>, String> {
    let mut at = start;
    let mut result = vec![];
    for _ in 0..3 {
        let Some(next) = due(config, at)? else { break };
        result.push(next);
        at = next;
    }
    Ok(result)
}
fn workflow(c: &Connection, id: i64) -> Result<Workflow, String> {
    let value: String = c
        .query_row("SELECT graph FROM workflows WHERE id=?", [id], |r| r.get(0))
        .map_err(missing)?;
    decode(&value)
}
fn job(c: &Connection, cfg: &Schedule) -> Result<Job, String> {
    let (agent, workflow) = match cfg.target {
        Target::Agent(agent) => {
            agents::get(c, agent)?;
            (Some(agent), None)
        }
        Target::Workflow(id) => {
            let graph = workflow(c, id)?;
            graph.validate(c)?;
            (None, Some(graph))
        }
    };
    Ok(Job {
        agent,
        workflow,
        prompt: cfg.prompt.clone(),
        limits: cfg.limits,
    })
}
fn enqueue(
    c: &Connection,
    schedule: Option<i64>,
    workflow: Option<i64>,
    name: &str,
    job: &Job,
    scheduled: bool,
) -> Result<i64, String> {
    if c.query_row(
        "SELECT count(*) FROM automation_runs WHERE status='queued'",
        [],
        |r| r.get::<_, i64>(0),
    )
    .map_err(db_err)?
        >= 32
    {
        return Err("The automation queue is full.".into());
    }
    c.execute("INSERT INTO automation_runs(schedule_id,workflow_id,name,job,scheduled,status,created) VALUES(?,?,?,?,?,'queued',?)",
        params![schedule,workflow,name,encode(job)?,scheduled,db::now()]).map_err(db_err)?;
    Ok(c.last_insert_rowid())
}
fn claim_due(c: &mut Connection, now: i64) -> Result<(), String> {
    let tx = c.transaction().map_err(db_err)?;
    let due_items = {
        let mut q=tx.prepare("SELECT id,config,next_at FROM schedules WHERE next_at<=? ORDER BY next_at,id LIMIT 64").map_err(db_err)?;
        let rows = q
            .query_map([now], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .map_err(db_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_err)?
    };
    for (id, config, at) in due_items {
        let cfg: Schedule = decode(&config)?;
        let next = if cfg.enabled {
            due(&cfg, now).ok().flatten()
        } else {
            None
        };
        if tx
            .execute(
                "UPDATE schedules SET next_at=? WHERE id=? AND next_at=?",
                params![next, id, at],
            )
            .map_err(db_err)?
            == 0
            || !cfg.enabled
        {
            continue;
        }
        if tx.query_row("SELECT EXISTS(SELECT 1 FROM automation_runs WHERE schedule_id=? AND status IN ('queued','running','approval'))",[id],|r|r.get::<_,bool>(0)).map_err(db_err)?{continue}
        let result = if now - at > 30000 && !cfg.catchup {
            Err("Missed run skipped.".into())
        } else {
            job(&tx, &cfg).and_then(|j| {
                enqueue(
                    &tx,
                    Some(id),
                    match cfg.target {
                        Target::Workflow(n) => Some(n),
                        _ => None,
                    },
                    &cfg.name,
                    &j,
                    true,
                )
            })
        };
        if let Err(message) = result {
            tx.execute("INSERT INTO automation_runs(schedule_id,name,job,scheduled,status,created,ended,error) VALUES(?,?,'{}',1,?,?,?,?)",params![id,cfg.name,if message=="Missed run skipped."{"skipped"}else{"blocked"},now,now,message]).map_err(db_err)?;
        }
    }
    tx.commit().map_err(db_err)
}
struct Run {
    id: i64,
    job: Job,
    scheduled: bool,
}
fn claim_job(c: &Connection) -> Result<Option<Run>, String> {
    let next=c.query_row("SELECT id,job,scheduled FROM automation_runs WHERE status='queued' ORDER BY id LIMIT 1",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,bool>(2)?))).optional().map_err(db_err)?;
    let Some((id, s, scheduled)) = next else {
        return Ok(None);
    };
    if c.execute(
        "UPDATE automation_runs SET status='running',started=? WHERE id=? AND status='queued'",
        params![db::now(), id],
    )
    .map_err(db_err)?
        == 0
    {
        return Ok(None);
    }
    match decode(&s) {
        Ok(job) => Ok(Some(Run { id, job, scheduled })),
        Err(e) => {
            finish(c, id, "blocked", None, Some(&e))?;
            Ok(None)
        }
    }
}
fn finish(
    c: &Connection,
    id: i64,
    status: &str,
    output: Option<&str>,
    error: Option<&str>,
) -> Result<(), String> {
    c.execute(
        "UPDATE automation_runs SET status=?,output=?,error=?,ended=? WHERE id=?",
        params![status, output, error, db::now(), id],
    )
    .map_err(db_err)?;
    if status == "done" {
        crate::media::copy_report(c, id)?
    }
    Ok(())
}
fn local_model(c: &Connection, preferred: Option<&str>) -> Result<&'static catalog::Model, String> {
    let configured: String = c
        .query_row(
            "SELECT model FROM routes WHERE provider='ollama' AND enabled=1",
            [],
            |r| r.get(0),
        )
        .map_err(|_| "Enable a local Ollama model in Providers.")?;
    let id = preferred
        .filter(|id| id.starts_with("ollama/"))
        .unwrap_or(&configured);
    let model = catalog::model(id)?;
    if model.provider != "ollama" || !ollama::installed(id) || ollama::binary().is_none() {
        return Err("The selected Ollama model is not installed locally.".into());
    }
    Ok(model)
}
async fn generate(
    store: &Store,
    run: i64,
    agent: i64,
    prompt: &str,
    previous: &str,
    budget: &mut u32,
) -> Result<String, String> {
    report_prompt(prompt)?;
    let (profile, model) = {
        let s = store.lock().map_err(|_| DB_ERR)?;
        let profile = agents::get(&s.db, agent)?;
        let model = local_model(&s.db, profile.model.as_deref())?;
        (profile, model)
    };
    if *budget < 32 {
        return Err("The workflow reached its output token cap.".into());
    }
    let allowance = (*budget).min(1024);
    let input = graph::content(prompt, previous, &profile.prompt);
    guard(&input.text)?;
    let answer = ollama::run_capped(model, &[], &input, |_| {}, Some(allowance))
        .await
        .map_err(|e| e.message().to_owned())?;
    let spent = answer
        .output
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(allowance);
    *budget = budget.saturating_sub(spent);
    guard(&answer.text)?;
    let s = store.lock().map_err(|_| DB_ERR)?;
    s.db.execute(
        "UPDATE automation_runs SET tokens=tokens+? WHERE id=?",
        params![spent, run],
    )
    .map_err(db_err)?;
    s.db.execute("INSERT INTO usage_samples(agent_id,provider_id,model,tokens_in,tokens_out,status,at) VALUES(?,'ollama',?,?,?,'done',?)",params![agent,model.id,answer.input,answer.output,db::now()]).map_err(db_err)?;
    Ok(answer.text.chars().take(24000).collect())
}
async fn checkpoint(store: &Store, id: i64, title: &str) -> Result<(), String> {
    {
        let s = store.lock().map_err(|_| DB_ERR)?;
        s.db.execute(
            "UPDATE automation_runs SET status='approval', error=?,decision=NULL WHERE id=?",
            params![title, id],
        )
        .map_err(db_err)?;
    }
    loop {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let s = store.lock().map_err(|_| DB_ERR)?;
        let decision: Option<bool> =
            s.db.query_row(
                "SELECT decision FROM automation_runs WHERE id=?",
                [id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if let Some(allowed) = decision {
            if !allowed {
                return Err("Approval denied.".into());
            }
            s.db.execute(
                "UPDATE automation_runs SET status='running',error=NULL WHERE id=?",
                [id],
            )
            .map_err(db_err)?;
            return Ok(());
        }
    }
}
async fn execute(store: &Store, run: &Run) -> Result<String, String> {
    let mut budget = run.job.limits.tokens;
    if !run.job.prompt.trim().is_empty() {
        report_prompt(&run.job.prompt)?
    }
    let Some(g) = &run.job.workflow else {
        return generate(
            store,
            run.id,
            run.job.agent.ok_or("No agent selected.")?,
            &run.job.prompt,
            "",
            &mut budget,
        )
        .await;
    };
    let mut output = run.job.prompt.clone();
    let mut id = g.start()?;
    for _ in 0..12 {
        {
            let s = store.lock().map_err(|_| DB_ERR)?;
            s.db.execute(
                "UPDATE automation_runs SET node=? WHERE id=?",
                params![id, run.id],
            )
            .map_err(db_err)?;
        }
        id = match &g.node(id)?.step {
            Step::Trigger { next } => *next,
            Step::Agent {
                agent,
                prompt,
                next,
            } => {
                output = generate(store, run.id, *agent, prompt, &output, &mut budget).await?;
                *next
            }
            Step::Condition { contains, yes, no } => {
                if output.to_lowercase().contains(&contains.to_lowercase()) {
                    *yes
                } else {
                    *no
                }
            }
            Step::Approval { title, next } => {
                if run.scheduled {
                    return Err("Unattended run blocked at an approval step.".into());
                }
                checkpoint(store, run.id, title).await?;
                *next
            }
            Step::Output {} => return Ok(output),
        };
    }
    Err("Workflow reached the step cap.".into())
}
pub fn start(app: AppHandle) {
    app.manage(Active::new(None));
    let scheduler = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            if let Ok(mut s) = scheduler.state::<Store>().lock() {
                let _ = claim_due(&mut s.db, db::now());
            }
        }
    });
    tauri::async_runtime::spawn(async move {
        let store = app.state::<Store>();
        let active = app.state::<Active>();
        loop {
            tokio::time::sleep(Duration::from_millis(350)).await;
            let token = CancellationToken::new();
            let run = {
                let Ok(mut current) = active.lock() else {
                    break;
                };
                let Ok(state) = store.lock() else { break };
                let Ok(Some(run)) = claim_job(&state.db) else {
                    continue;
                };
                *current = Some((run.id, token.clone()));
                run
            };
            let (status, output, error) = tokio::select! {biased;
                _=token.cancelled()=>("stopped",None,Some("Stopped by user.".into())),
                result=tokio::time::timeout(Duration::from_secs(run.job.limits.seconds),execute(&store,&run))=>match result{
                    Ok(Ok(output))=>("done",Some(output),None),
                    Ok(Err(error))=>{
                        let status=if error.contains("blocked")||error.contains("restricted")||error.contains("Approval denied"){"blocked"}else{"failed"};
                        (status,None,Some(error))
                    },
                    Err(_)=>("failed",None,Some("The run reached its time cap.".into()))
                }
            };
            if let Ok(mut current) = active.lock() {
                if let Ok(s) = store.lock() {
                    let _ = finish(&s.db, run.id, status, output.as_deref(), error.as_deref());
                }
                *current = None;
            }
        }
    });
}
