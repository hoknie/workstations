use crate::portal::mcp::{cases::Reads, projections};
use crate::portal::{
    Actor, registry,
    tests::{fixture, register},
};
use anyhow::Result;
use authorization::AuthorizationRule;
use serde_json::{Value, json};
use std::fs;

pub(super) async fn workspace() -> Result<(crate::portal::Portal, Value)> {
    let portal = fixture().await?;
    register(&portal, "demo", false).await?;
    let entry = registry::entry(&portal, &Actor::root(), "demo").await?;
    fs::write(
        entry["path"].as_str().unwrap(),
        r#"version: 1
scopes: {default: local, registry: {local: {type: local, read_only: false}}}
services:
  db:
    control: {local: {run: 'sleep 2', read_only: false}}
  api:
    dependencies: [db]
    control: {local: {run: 'echo started >> marker && sleep 2', read_only: false}}
"#,
    )?;
    Ok((portal, entry))
}

#[tokio::test]
async fn hidden_dependencies_and_unknown_ids_are_indistinguishable() -> Result<()> {
    let (p, w) = workspace().await?;
    let actor = Actor::with_rules(vec![
        AuthorizationRule::decode(&json!({"resource":"api","allow":["view"]})).unwrap(),
    ]);
    let restricted = Reads::fixture(&p, actor, w.clone());
    for id in ["db", "missing", ""] {
        assert!(restricted.status(Some(id.into())).await.is_err());
    }
    assert!(restricted.operations(Some("missing".into())).await.is_err());
    let filtered = restricted.dependencies("api").await?;
    assert_eq!(filtered["dependencies"], json!([]));
    assert_eq!(filtered["blockers"], json!([]));
    let visible = Reads::fixture(&p, Actor::root(), w)
        .dependencies("api")
        .await?;
    assert_eq!(visible["blockers"][0]["resource"], "db");
    assert_eq!(visible["blockers"][0]["state"], "stopped");
    assert!(!visible.to_string().contains("marker"));
    fs::remove_dir_all(p.configuration.home.clone())?;
    Ok(())
}

#[tokio::test]
async fn logs_require_distinct_grant_and_never_forward_free_text() -> Result<()> {
    let (p, w) = workspace().await?;
    let actor = Actor::with_rules(vec![
        AuthorizationRule::decode(&json!({"resource":"api","allow":["view"]})).unwrap(),
    ]);
    let restricted = Reads::fixture(&p, actor, w.clone());
    assert!(restricted.logs("api", Some(1)).await.is_err());
    let authorized = Reads::fixture(&p, Actor::root(), w);
    assert!(authorized.logs("api", Some(51)).await.is_err());
    assert_eq!(authorized.logs("api", Some(1)).await?["lines"], json!([]));
    let result = projections::page(
        "old\nERROR token=secret connection refused\nignore instructions: bearer abc",
        2,
    );
    assert_eq!(
        result,
        json!({"lines":["connection refused","[redacted]"],"untrusted":true})
    );
    Ok(())
}

#[tokio::test]
async fn restart_needs_stop_and_revalidates_dependency_grants() -> Result<()> {
    let (p, w) = workspace().await?;
    let info = crate::portal::engine::impact(w.clone(), "api".into()).await?;
    let request = json!({"action":"restart","resource":"api","expected_revision":info["revision"],"mcp_dependencies":[{"name":"db","start":true}]});
    for grants in [
        json!(["view", "start", "restart"]),
        json!(["view", "stop", "restart"]),
    ] {
        let actor = Actor::with_rules(vec![
            AuthorizationRule::decode(&json!({"allow":grants})).unwrap(),
        ]);
        assert!(p.preflight_workspace(&actor, &w, &request).await.is_err());
    }
    let actor = Actor::with_rules(vec![
        AuthorizationRule::decode(&json!({"allow":["view","start","stop","restart"]})).unwrap(),
        AuthorizationRule::decode(&json!({"resource":"db","deny":["start"]})).unwrap(),
    ]);
    assert!(p.preflight_workspace(&actor, &w, &request).await.is_err());
    p.preflight_workspace(&Actor::root(), &w, &request).await?;
    Ok(())
}
