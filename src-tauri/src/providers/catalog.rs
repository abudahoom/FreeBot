use super::{codex, ollama, vault};
use crate::db::{now, DB_ERR};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
#[derive(Deserialize, Debug)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub provider: String,
}
pub static MODELS: LazyLock<Vec<Model>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/models.json")).expect("invalid model catalog")
});
pub fn model(id: &str) -> Result<&'static Model, String> {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .ok_or("Unknown model.".into())
}
pub fn valid(p: &str) -> bool {
    matches!(p, "codex" | "gemini" | "opencode" | "claude" | "ollama")
}
#[derive(Serialize, Clone, Debug, Default)]
pub struct Route {
    pub provider: String,
    pub enabled: bool,
    pub model: String,
    pub ready: bool,
    pub local_models: Vec<String>,
    pub key: bool,
    pub cooldown: i64,
    pub checked: Option<i64>,
    pub used: Option<f64>,
    pub resets: Option<i64>,
    pub secondary: Option<f64>,
    pub secondary_reset: Option<i64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub provider: String,
    pub enabled: bool,
    pub model: String,
}
pub fn save(db: &mut Connection, settings: Vec<Setting>) -> Result<(), String> {
    if settings.len() != 5 {
        return Err("Expected five providers.".into());
    }
    let mut seen = std::collections::HashSet::new();
    let tx = db.transaction().map_err(|_| DB_ERR)?;
    for (i, s) in settings.iter().enumerate() {
        if !seen.insert(&s.provider) || model(&s.model)?.provider != s.provider {
            return Err("Invalid routing settings.".into());
        }
        tx.execute(
            "UPDATE routes SET enabled=?,model=?,position=? WHERE provider=?",
            params![s.enabled, s.model, i, s.provider],
        )
        .map_err(|_| DB_ERR)?;
    }
    tx.commit().map_err(|_| DB_ERR.into())
}
pub fn routes(db: &Connection) -> Result<Vec<Route>, String> {
    let mut q=db.prepare("SELECT provider,enabled,model,coalesce(cooldown_until,0),checked,used,resets,secondary,secondary_reset FROM routes JOIN providers ON id=provider ORDER BY position").map_err(|_|DB_ERR)?;
    let rows = q
        .query_map([], |r| {
            let provider: String = r.get(0)?;
            let chosen: String = r.get(2)?;
            let key = provider != "codex"
                && provider != "ollama"
                && vault::for_provider(&provider)
                    .and_then(|entry| vault::read(&entry))
                    .ok()
                    .flatten()
                    .is_some();
            let ready = match provider.as_str() {
                "codex" => codex::binary().is_some(),
                "opencode" => true,
                "ollama" => ollama::binary().is_some() && ollama::installed(&chosen),
                _ => key,
            };
            Ok(Route {
                provider: provider.clone(),
                enabled: r.get(1)?,
                model: r.get(2)?,
                ready,
                local_models: if provider == "ollama" {
                    MODELS
                        .iter()
                        .filter(|m| m.provider == "ollama" && ollama::installed(&m.id))
                        .map(|m| m.id.clone())
                        .collect()
                } else {
                    vec![]
                },
                key,
                cooldown: r.get(3)?,
                checked: r.get(4)?,
                used: r.get(5)?,
                resets: r.get(6)?,
                secondary: r.get(7)?,
                secondary_reset: r.get(8)?,
            })
        })
        .map_err(|_| DB_ERR)?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|_| DB_ERR.into())
}
#[derive(Serialize)]
pub struct Sample {
    agent: String,
    provider: String,
    model: String,
    day: i64,
    requests: i64,
    success: i64,
    input: Option<i64>,
    output: Option<i64>,
    reported: i64,
}
pub fn usage(db: &Connection) -> Result<Vec<Sample>, String> {
    let mut q=db.prepare("SELECT provider_id,model,at/86400000,count(*),sum(status='done'),sum(tokens_in),sum(tokens_out),count(tokens_in),agents.name FROM usage_samples JOIN agents ON agents.id=usage_samples.agent_id WHERE at>=? GROUP BY 1,2,3,9 ORDER BY 3").map_err(|_|DB_ERR)?;
    let rows = q
        .query_map([(now() / 86400000 - 29) * 86400000], |r| {
            Ok(Sample {
                provider: r.get(0)?,
                model: r.get(1)?,
                day: r.get(2)?,
                requests: r.get(3)?,
                success: r.get(4)?,
                input: r.get(5)?,
                output: r.get(6)?,
                reported: r.get(7)?,
                agent: r.get(8)?,
            })
        })
        .map_err(|_| DB_ERR)?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|_| DB_ERR.into())
}
