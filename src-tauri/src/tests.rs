use crate::{
    db::{self, Attachment, Change, Content},
    orchestrator::{privacy::PAUSE, run::Engine},
    providers::{gemini, vault},
};
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
};
use tempfile::tempdir;
fn input() -> Content {
    Content {
        text: "hi".into(),
        file: None,
    }
}
fn engine() -> Engine {
    Engine {
        db: db::open(Path::new(":memory:")).unwrap(),
        active: Default::default(),
        approvals: Default::default(),
    }
}
#[test]
fn restart_search_pin_and_cascade() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("freebot.db");
    let mut msg = input();
    msg.file = Some(Attachment {
        name: "sample.md".into(),
        text: "example".into(),
    });
    {
        let mut db = db::open(&path).unwrap();
        let (run, _) = db::begin(&db, 1).unwrap();
        db::finish(&mut db, 1, run, &msg, &Ok("Hello!".into())).unwrap();
        db::create(&db).unwrap();
        db::change(&db, 1, Change::Pin(true)).unwrap();
    }
    let db = db::open(&path).unwrap();
    let all = db::list(&db).unwrap();
    assert!(all[0].pinned && all[0].unread);
    assert_eq!(all[0].messages[0].content, msg);
    assert_eq!(all[0].messages[1].content.text, "Hello!");
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM messages_fts WHERE messages_fts MATCH 'hello'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    db::change(&db, 1, Change::Delete).unwrap();
    for table in ["messages", "runs", "messages_fts"] {
        assert_eq!(
            db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        )
    }
}
#[tokio::test]
async fn private_blocked_before_credentials_or_network() {
    let app = engine();
    db::change(&app.db, 1, Change::Private(true)).unwrap();
    let store = std::sync::Mutex::new(app);
    let result = crate::orchestrator::run::chat(&store, 1, input(), |_| panic!()).await;
    assert_eq!(result.unwrap_err(), PAUSE);
    assert_eq!(
        store
            .lock()
            .unwrap()
            .db
            .query_row("SELECT COUNT(*) FROM runs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    )
}
#[test]
fn limit_and_stop() {
    let mut app = engine();
    let (_, _, cancel) = app.start(1, &input()).unwrap();
    assert!(app.start(1, &input()).is_err());
    for _ in 0..2 {
        let id = db::create(&app.db).unwrap();
        app.start(id, &input()).unwrap();
    }
    let id = db::create(&app.db).unwrap();
    assert!(app.start(id, &input()).is_err());
    app.active[&1].cancel();
    assert!(cancel.is_cancelled());
}
#[test]
fn failed_turn_is_not_sent_as_context() {
    let mut app = engine();
    let (run, _) = db::begin(&app.db, 1).unwrap();
    db::finish(&mut app.db, 1, run, &input(), &Err(gemini::NETWORK.into())).unwrap();
    assert!(db::begin(&app.db, 1).unwrap().1.is_empty());
}
#[test]
fn validates_input() {
    let mut msg = input();
    msg.text.clear();
    assert!(msg.validate().is_err());
    msg.file = Some(Attachment {
        name: "../bad".into(),
        text: "abc".into(),
    });
    assert!(msg.validate().is_err());
    msg.file = None;
    msg.text = "x".repeat(64001);
    assert!(msg.validate().is_err())
}
#[test]
fn credential_roundtrip_and_appdata_scan() {
    let dir = tempdir().unwrap();
    let entry = keyring::Entry::new("FreeBot-QA", &format!("temp-{}", db::now())).unwrap();
    let fake = format!("test-only-{}-{}", db::now(), std::process::id());
    vault::save(&entry, &fake).unwrap();
    let stored = vault::read(&entry).unwrap().unwrap();
    vault::remove(&entry).unwrap();
    assert!(vault::read(&entry).unwrap().is_none());
    assert_eq!(stored.as_str(), fake);
    let mut db = db::open(&dir.path().join("freebot.db")).unwrap();
    let (run, h) = db::begin(&db, 1).unwrap();
    assert!(!gemini::body(&h, &input()).to_string().contains(&fake));
    db::finish(&mut db, 1, run, &input(), &Ok("hello".into())).unwrap();
    for f in dir.path().read_dir().unwrap() {
        assert!(!std::fs::read(f.unwrap().path())
            .unwrap()
            .windows(fake.len())
            .any(|w| w == fake.as_bytes()))
    }
}
async fn fake_response(code: u16, payload: &'static str) -> reqwest::Response {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let mut buf = [0; 1024];
        let _size = sock.read(&mut buf).unwrap();
        write!(sock,"HTTP/1.1 {code} Test\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",payload.len()).unwrap();
        for chunk in payload.as_bytes().chunks(7) {
            sock.write_all(chunk).unwrap();
        }
    });
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .get(url)
        .send()
        .await
        .unwrap()
}
#[tokio::test]
async fn streams_sse_and_ignores_thoughts() {
    let r=fake_response(200,"data: {\"candidates\":[{\"content\":{\"parts\":[{\"thought\":true,\"text\":\"hidden\"},{\"text\":\"Hello\"}]}}]}\r\n\r\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\" 🌎\"}]},\"finishReason\":\"STOP\"}]}\n\n").await;
    let mut chunks = vec![];
    let reply = gemini::consume(r, |s| chunks.push(s)).await.unwrap();
    assert_eq!(reply, "Hello 🌎");
    assert_eq!(chunks, ["Hello", " 🌎"]);
}
#[tokio::test]
async fn handles_truncated_and_quota() {
    let r = fake_response(
        200,
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"partial\"}]}}]}\n\n",
    )
    .await;
    assert!(gemini::consume(r, |_| {}).await.is_err());
    let r = fake_response(429, "").await;
    assert!(gemini::consume(r, |_| {})
        .await
        .unwrap_err()
        .starts_with("Rate limited"))
}
