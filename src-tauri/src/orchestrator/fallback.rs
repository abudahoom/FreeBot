use super::privacy::allow_cloud;
use crate::{
    db::{now, DB_ERR},
    providers::{
        catalog::{self, Route},
        Failure,
    },
};
use rusqlite::Connection;
#[derive(Debug, PartialEq)]
pub enum Action {
    Wait(u64),
    Switch(Option<i64>),
    Fail,
}
pub fn action(e: &Failure, retries: usize, paid: bool) -> Action {
    match e {
        Failure::Quota(at) => Action::Switch(Some(at.unwrap_or_else(|| now() + 1_800_000))),
        Failure::Rate(wait) if *wait > 60 => {
            Action::Switch(Some(now() + (*wait).min(604800) as i64 * 1000))
        }
        Failure::Rate(_) | Failure::Network if retries < 3 && !paid => {
            let retry = if let Failure::Rate(n) = e { *n } else { 0 };
            Action::Wait(
                [2, 8, 30][retries]
                    .max(retry)
                    .saturating_mul(1000)
                    .saturating_add((now() % 400) as u64),
            )
        }
        Failure::Network | Failure::Rate(_) | Failure::Unavailable => Action::Switch(None),
        _ => Action::Fail,
    }
}
pub fn plan(
    mut routes: Vec<Route>,
    choice: Option<String>,
    private: bool,
) -> Result<Vec<Route>, String> {
    allow_cloud(private)?;
    if let Some(m) = choice {
        let target = catalog::model(&m)?;
        let i = routes
            .iter()
            .position(|r| r.provider == target.provider && r.enabled && r.ready)
            .ok_or("Enable the selected model in Providers first.")?;
        let mut selected = routes.remove(i);
        selected.model = m;
        if target.provider == "ollama"
            && !selected.local_models.is_empty()
            && !selected.local_models.contains(&selected.model)
        {
            return Err("Install this model in Ollama or choose another in Providers.".into());
        }
        if target.provider == "ollama" {
            routes.clear();
        }
        routes.insert(0, selected);
    }
    routes.retain(|r| r.enabled && r.ready);
    for r in &routes {
        if catalog::model(&r.model)?.provider != r.provider {
            return Err("Invalid provider configuration.".into());
        }
    }
    if routes.is_empty() {
        return Err("Connect a model in Providers first.".into());
    }
    Ok(routes)
}
pub fn load(db: &Connection, id: i64, agent: &crate::agents::Agent) -> Result<Vec<Route>, String> {
    let (private,owner,mut choice):(bool,i64,Option<String>)=db.query_row("SELECT private,agent_id,(SELECT model FROM preferences WHERE thread_id=?1) FROM threads WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|DB_ERR)?;
    if private {
        if owner != agent.id {
            return Err(super::privacy::PAUSE.into());
        }
        let model: String = db
            .query_row(
                "SELECT model FROM routes WHERE provider='ollama' AND enabled=1",
                [],
                |r| r.get(0),
            )
            .map_err(|_| super::privacy::PAUSE)?;
        let model = choice
            .filter(|name| name.starts_with("ollama/"))
            .unwrap_or(model);
        if catalog::model(&model)?.provider != "ollama"
            || !crate::providers::ollama::installed(&model)
            || crate::providers::ollama::binary().is_none()
        {
            return Err(super::privacy::PAUSE.into());
        }
        return Ok(vec![Route {
            provider: "ollama".into(),
            model,
            enabled: true,
            ready: true,
            ..Default::default()
        }]);
    }
    if owner != agent.id && agent.model.is_some() {
        choice = agent.model.clone()
    }
    plan(catalog::routes(db)?, choice, false)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn mock(id: &str) -> Route {
        Route {
            provider: catalog::model(id).unwrap().provider.clone(),
            model: id.into(),
            ready: true,
            enabled: true,
            ..Default::default()
        }
    }
    #[test]
    fn explicit_local_never_leaves_machine() {
        let local = "ollama/gemma3:latest";
        let routes = plan(
            vec![mock("codex-default"), mock(local)],
            Some(local.into()),
            false,
        )
        .unwrap();
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].provider, "ollama");
    }
    #[test]
    fn public_handoff_private_pause() {
        let r = vec![mock("codex-default"), mock("gemini-3.5-flash-lite")];
        assert!(plan(r.clone(), None, true).is_err());
        let p = plan(r, None, false).unwrap();
        assert_eq!(
            action(&Failure::Quota(Some(100)), 0, false),
            Action::Switch(Some(100))
        );
        assert_eq!(p[1].provider, "gemini");
    }
    #[test]
    fn rate_delays_are_bounded_and_respect_retry_after() {
        for (i, n) in [2000, 8000, 30000].iter().enumerate() {
            assert!(
                matches!(action(&Failure::Rate(0),i,false),Action::Wait(ms) if ms>=*n&&ms<*n+400)
            )
        }
        assert!(matches!(action(&Failure::Rate(12),0,false),Action::Wait(ms) if ms>=12000));
        assert!(
            matches!(action(&Failure::Rate(3600),0,false),Action::Switch(Some(t)) if t>now()+3_599_000)
        );
        assert_eq!(action(&Failure::Rate(0), 3, false), Action::Switch(None));
        assert_eq!(action(&Failure::Network, 0, true), Action::Switch(None))
    }
    #[test]
    fn only_exact_catalog_entries() {
        assert_eq!(
            catalog::MODELS
                .iter()
                .filter(|m| m.provider == "opencode")
                .count(),
            10
        );
        assert!(catalog::model("deepseek-v4.1-flash").is_err());
        assert!(catalog::model("deepseek-v4.1-flash-free").is_ok());
    }
}
