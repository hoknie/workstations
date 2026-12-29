use crate::portal::types::startup::PortalStartup;
use crate::portal::{Actor, Portal, access};
use anyhow::Result;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use uuid::Uuid;
pub(super) async fn fixture() -> Result<(Portal, PathBuf, Value)> {
    let dir = std::env::temp_dir().join(format!("ws-engine-{}", Uuid::new_v4()));
    let p = Portal::new(
        PortalStartup {
            home: dir.clone(),
            path: dir.join("portal.yaml"),
            cfg: json!({}),
            team: true,
        },
        "http://127.0.0.1:7321".into(),
    )
    .await?;
    let path = dir.join("workspace.yaml");
    fs::write(
        &path,
        r#"
version: 1
scopes: {default: local, registry: {local: {type: local, read_only: false}}}
default_profile: dev
profiles: {dev: {scope: local}, test: {scope: local}}
services:
  private:
    control: {local: {run: 'touch forbidden', read_only: false}}
  api:
    dependencies: [private]
    control:
      local:
        run: 'touch forbidden'
        read_only: false
        actions:
          version: {name: Version, command: 'echo ready'}
          slow: {name: Slow, command: 'touch active && sleep 5 && touch forbidden'}
          halt: {name: Halt, operation: stop}
"#,
    )?;
    Ok((p, dir, json!({"id":"a","path":path.canonicalize()?})))
}

#[tokio::test]
async fn projected_status_and_command_scope_agree() -> Result<()> {
    let (p, dir, w) = fixture().await?;
    let grant = json!({"workspace":"a","resource":"api","allow":["view","start","action:version","action:halt"]});
    let issue =
        json!({"kind":"tokens","action":"save","value":{"name":"automation","grants":[grant]}});
    let created = access::manage(&p, &Actor::root(), &issue).await?;
    let actor = access::authenticate(&p, created["secret"].as_str().unwrap()).await?;
    let layout = p
        .execute_workspace(&actor, &w, &json!({"action":"layout"}))
        .await?;
    assert_eq!(layout["services"].as_array().unwrap().len(), 1);
    let initial = &layout["services"][0];
    assert_eq!(initial["name"], "api");
    assert_eq!(initial["state"], "unreported");
    assert_eq!(initial["dependencies"], json!([]));
    assert_eq!(initial["pending_dependencies"], json!([]));
    assert_eq!(initial["launch"], Value::Null);
    let status = p
        .execute_workspace(&actor, &w, &json!({"action":"status"}))
        .await?;
    assert_eq!(status["services"].as_array().unwrap().len(), 1);
    let row = &status["services"][0];
    assert_eq!(row["name"], "api");
    assert_eq!(row["dependencies"], json!([]));
    assert_eq!(row["actions"].as_array().unwrap().len(), 1);
    let builtin = p
        .preflight_workspace(
            &Actor::root(),
            &w,
            &json!({"action":"action","resource":"api","task":"halt"}),
        )
        .await?;
    assert_eq!(builtin["operation"], "stop");
    assert!(workspaces::strings(&row["allowed"]).any(|op| op == "up"));
    for request in [
        json!({"action":"start","resources":["private"]}),
        json!({"action":"start","resources":["api","private"]}),
        json!({"action":"start","resource":"api","names":["private"]}),
        json!({"action":"start"}),
        json!({"action":"action","resource":"api","task":"echo ready"}),
        json!({"action":"action","resource":"api","task":"halt"}),
        json!({"action":"force_stop","resource":"api"}),
        json!({"action":"variables","task":"KEY","resource":"api"}),
        json!({"action":"profile","profile":"test"}),
    ] {
        assert!(
            p.preflight_workspace(&actor, &w, &request).await.is_err(),
            "{request}"
        );
    }
    p.preflight_workspace(
        &actor,
        &w,
        &json!({"action":"action","resource":"api","task":"version"}),
    )
    .await?;
    let _ = p
        .execute_workspace(
            &actor,
            &w,
            &json!({"action":"start","resource":"api","startable":["private"]}),
        )
        .await;
    assert!(!dir.join("forbidden").exists());
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
async fn profile_and_revision_are_checked_again_at_execution() -> Result<()> {
    let (p, dir, w) = fixture().await?;
    let actor = Actor::root();
    let request =
        json!({"action":"action","resource":"api","task":"version","expected_profile":"dev"});
    let validated = p.preflight_workspace(&actor, &w, &request).await?;
    assert_eq!(validated["profile"], "dev");
    assert!(validated["revision"].is_string());
    let mut stale = request.clone();
    stale["expected_revision"] = json!("outdated");
    assert!(p.execute_workspace(&actor, &w, &stale).await.is_err());
    let meta = super::local::read(&w, workspaces::Operation::Describe)?;
    let approved = actor.authorize_command("a", &request, &meta)?;
    let result = p.execute_workspace(&actor, &w, &request).await?;
    assert!(result.to_string().contains("ready"));
    let selected = p
        .execute_workspace(
            &actor,
            &w,
            &json!({"action":"profile","next_profile":"test"}),
        )
        .await?;
    assert_eq!(selected["profile"], "test");
    assert!(super::local::perform(&w, &approved).is_err());
    assert!(p.preflight_workspace(&actor, &w, &request).await.is_err());
    fs::remove_dir_all(dir)?;
    Ok(())
}
