use super::*;
use graph::Node;

fn schedule(now: i64) -> Schedule {
    Schedule {
        name: "Planning report".into(),
        target: Target::Agent(1),
        prompt: "Write a planning report".into(),
        repeat: Repeat::Once(now),
        timezone: "Asia/Riyadh".into(),
        catchup: true,
        enabled: true,
        limits: Limits {
            seconds: 120,
            tokens: 128,
        },
    }
}
fn database() -> Connection {
    db::open(std::path::Path::new(":memory:")).unwrap()
}
fn add(c: &Connection, cfg: &Schedule, at: i64) {
    c.execute(
        "INSERT INTO schedules(config,next_at) VALUES(?,?)",
        params![encode(cfg).unwrap(), at],
    )
    .unwrap();
}
fn state(c: Connection) -> Store {
    Store::new(crate::orchestrator::run::Engine {
        db: c,
        active: Default::default(),
        approvals: Default::default(),
    })
}
fn node(id: u32, step: Step) -> Node {
    Node {
        id,
        step,
        x: 0.,
        y: 0.,
    }
}

#[test]
fn catchup_once_skip_and_recheck_after_clock_jump() {
    let mut c = database();
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-19T09:05:15Z")
        .unwrap()
        .timestamp_millis();
    let mut cfg = schedule(now);
    cfg.repeat = Repeat::Cron("* * * * *".into());
    add(&c, &cfg, now - 180000);
    cfg.catchup = false;
    add(&c, &cfg, now - 180000);
    claim_due(&mut c, now).unwrap();
    claim_due(&mut c, now + 1000).unwrap();
    let data = snapshot(&c).unwrap();
    assert_eq!(data["runs"].as_array().unwrap().len(), 2);
    assert_eq!(data["runs"][0]["status"], "queued");
    assert_eq!(data["runs"][1]["status"], "skipped");
    assert!(data["schedules"][0]["next"].as_i64().unwrap() > now);
    claim_due(&mut c, now + 59000).unwrap();
    assert_eq!(
        c.query_row(
            "SELECT count(*) FROM automation_runs WHERE schedule_id=1",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
}
#[test]
fn once_claimed_only_once_and_serialized_with_ui_shape() {
    let mut c = database();
    let now = db::now();
    let config:Schedule=serde_json::from_value(json!({"name":"Draft","target":"agent","target_id":1,"prompt":"Report","repeat":{"kind":"once","value":now},"timezone":"Asia/Riyadh","catchup":true,"enabled":true,"limits":{"seconds":60,"tokens":80}})).unwrap();
    add(&c, &config, now);
    claim_due(&mut c, now).unwrap();
    claim_due(&mut c, now + 2000).unwrap();
    let job = claim_job(&c).unwrap().unwrap();
    assert!(job.scheduled);
    assert!(claim_job(&c).unwrap().is_none());
    assert_eq!(snapshot(&c).unwrap()["schedules"][0]["next"], Value::Null);
}
#[test]
fn cron_uses_riyadh_local_time() {
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-19T05:00:00Z")
        .unwrap()
        .timestamp_millis();
    let mut cfg = schedule(now);
    cfg.repeat = Repeat::Cron("0 9 * * *".into());
    assert_eq!(due(&cfg, now).unwrap(), Some(now + 3600000));
}
#[tokio::test]
async fn restricted_action_is_blocked_before_loading_a_model() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.txt");
    std::fs::write(&path, "keep").unwrap();
    let mut c = database();
    let now = db::now();
    let mut config = schedule(now);
    config.prompt = "Delete test.txt".into();
    add(&c, &config, now);
    claim_due(&mut c, now).unwrap();
    let run = claim_job(&c).unwrap().unwrap();
    assert!(execute(&state(c), &run)
        .await
        .unwrap_err()
        .contains("restricted"));
    assert_eq!(std::fs::read_to_string(path).unwrap(), "keep");
}
#[tokio::test]
async fn workflow_cycles_fail_validation_and_execution_is_bounded() {
    let c = database();
    let g = Workflow {
        name: "Loop".into(),
        nodes: vec![
            node(1, Step::Trigger { next: 2 }),
            node(
                2,
                Step::Condition {
                    contains: "go".into(),
                    yes: 2,
                    no: 3,
                },
            ),
            node(3, Step::Output {}),
        ],
    };
    assert!(g.validate(&c).unwrap_err().contains("loop"));
    let id = enqueue(
        &c,
        None,
        None,
        &g.name,
        &Job {
            workflow: Some(g.clone()),
            agent: None,
            prompt: "go".into(),
            limits: Limits {
                seconds: 20,
                tokens: 80,
            },
        },
        false,
    )
    .unwrap();
    let run = claim_job(&c).unwrap().unwrap();
    assert_eq!(id, run.id);
    assert!(execute(&state(c), &run)
        .await
        .unwrap_err()
        .contains("step cap"));
}
#[tokio::test]
async fn scheduled_approval_never_waits_and_manual_approval_can_resume() {
    let c = database();
    let g = Workflow {
        name: "Review".into(),
        nodes: vec![
            node(1, Step::Trigger { next: 2 }),
            node(
                2,
                Step::Approval {
                    title: "Continue?".into(),
                    next: 3,
                },
            ),
            node(3, Step::Output {}),
        ],
    };
    g.validate(&c).unwrap();
    let j = Job {
        workflow: Some(g),
        agent: None,
        prompt: "Report ready".into(),
        limits: Limits {
            seconds: 30,
            tokens: 128,
        },
    };
    enqueue(&c, None, None, "Review", &j, true).unwrap();
    let scheduled = claim_job(&c).unwrap().unwrap();
    let s = state(c);
    assert!(execute(&s, &scheduled)
        .await
        .unwrap_err()
        .contains("approval step"));
    let manual = {
        let st = s.lock().unwrap();
        enqueue(&st.db, None, None, "Review", &j, false).unwrap();
        claim_job(&st.db).unwrap().unwrap()
    };
    let allow = async {
        tokio::time::sleep(Duration::from_millis(30)).await;
        let st = s.lock().unwrap();
        assert_eq!(
            st.db
                .execute(
                    "UPDATE automation_runs SET decision=1 WHERE id=? AND status='approval'",
                    [manual.id]
                )
                .unwrap(),
            1
        )
    };
    let (result, ()) = tokio::join!(execute(&s, &manual), allow);
    assert_eq!(result.unwrap(), "Report ready");
}
#[tokio::test]
#[ignore = "uses a locally installed Ollama model and no cloud credits"]
async fn local_scheduled_report() {
    let mut c = database();
    c.execute("UPDATE routes SET enabled=1 WHERE provider='ollama'", [])
        .unwrap();
    let now = db::now();
    add(&c, &schedule(now), now);
    claim_due(&mut c, now).unwrap();
    let run = claim_job(&c).unwrap().unwrap();
    let s = state(c);
    let report = tokio::time::timeout(Duration::from_secs(120), execute(&s, &run))
        .await
        .unwrap()
        .unwrap();
    assert!(!report.trim().is_empty());
}
