use super::{enrollment, execute, join, preflight, routes};
use crate::portal::{Actor, Portal, access};
use anyhow::Result;
use axum::{
    Json, Router,
    http::HeaderMap,
    routing::{get, post},
};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, time::Duration};
use tokio::{
    net::TcpListener,
    time::{sleep, timeout},
};
use uuid::Uuid;

pub(super) async fn fixture() -> Result<(Portal, PathBuf, Value)> {
    let dir = std::env::temp_dir().join(format!("ws-engine-{}", Uuid::new_v4()));
    let p = Portal::new(
        dir.clone(),
        dir.join("portal.yaml"),
        json!({}),
        true,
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
    let status = execute(&p, &actor, &w, &json!({"action":"status"})).await?;
    assert_eq!(status["services"].as_array().unwrap().len(), 1);
    let row = &status["services"][0];
    assert_eq!(row["name"], "api");
    assert_eq!(row["dependencies"], json!([]));
    assert_eq!(row["actions"].as_array().unwrap().len(), 1);
    let builtin = preflight(
        &p,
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
            preflight(&p, &actor, &w, &request).await.is_err(),
            "{request}"
        );
    }
    preflight(
        &p,
        &actor,
        &w,
        &json!({"action":"action","resource":"api","task":"version"}),
    )
    .await?;
    let _ = execute(
        &p,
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
    let validated = preflight(&p, &actor, &w, &request).await?;
    assert_eq!(validated["profile"], "dev");
    assert!(validated["revision"].is_string());
    let mut stale = request.clone();
    stale["expected_revision"] = json!("outdated");
    assert!(execute(&p, &actor, &w, &stale).await.is_err());
    let meta = super::local::read(&w, workspaces::Operation::Describe)?;
    let approved = super::commands::authorize(&actor, "a", &request, &meta)?;
    let result = execute(&p, &actor, &w, &request).await?;
    assert!(result.to_string().contains("ready"));
    let selected = execute(
        &p,
        &actor,
        &w,
        &json!({"action":"profile","next_profile":"test"}),
    )
    .await?;
    assert_eq!(selected["profile"], "test");
    assert!(super::local::perform(&w, &approved).is_err());
    assert!(preflight(&p, &actor, &w, &request).await.is_err());
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires loopback sockets"]
async fn direct_peer_negotiates_profile_and_filters_payload() -> Result<()> {
    let (p, dir, _) = fixture().await?;
    let actor = Actor::root();
    let socket = TcpListener::bind("127.0.0.1:0").await?;
    let origin = format!("http://{}", socket.local_addr()?);
    let snapshot = get(|h: HeaderMap| async move {
        let token = &h["authorization"];
        assert_eq!(h["x-workstation-portal"], "1");
        let mut data = json!({"instance":"test","services":[
            {"name":"api","allowed":["logs","start","bind"],"variables":{"KEY":"never"}}
        ]});
        if token == "Bearer secret" {
            data["portal"] = json!({"protocol":1,"profile":"dev","version":"2.0","capabilities":["expected_profile"]});
        } else if token == "Bearer future" {
            data["portal"] = json!({"protocol":99});
        } else {
            assert_eq!(token, "Bearer legacy");
        }
        Json(data)
    });
    let resource = post(|h: HeaderMap, Json(payload): Json<Value>| async move {
        let mut expected =
            json!({"resource":"api","action":"logs","log_offset":1,"instance":"test"});
        if h["authorization"] == "Bearer secret" {
            expected["expected_profile"] = json!("dev");
        }
        assert_eq!(payload, expected);
        Json(json!({"output":"log","internal":"never"}))
    });
    let app = Router::new()
        .route("/api/v1/snapshot", snapshot)
        .route("/api/v1/resource", resource);
    let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let mut w = json!({"id":"a","url":origin,"token":p.save_secret("secret")?});
    let snapshot = execute(&p, &actor, &w, &json!({"action":"status"})).await?;
    assert_eq!(snapshot["version"], "2.0");
    assert!(!snapshot.to_string().contains("never"));
    let logs = execute(
        &p,
        &actor,
        &w,
        &json!({"action":"logs","resource":"api","log_offset":1}),
    )
    .await?;
    assert_eq!(logs["output"], "log");
    assert!(logs["internal"].is_null());
    assert!(
        preflight(
            &p,
            &actor,
            &w,
            &json!({"action":"start","resource":"api","expected_profile":"other"})
        )
        .await
        .is_err()
    );
    assert!(
        preflight(&p, &actor, &w, &json!({"action":"bind","resource":"api"}))
            .await
            .is_err()
    );
    w["token"] = json!(p.save_secret("future")?);
    assert!(
        execute(&p, &actor, &w, &json!({"action":"status"}))
            .await
            .is_err()
    );
    w["token"] = json!(p.save_secret("legacy")?);
    let logs = execute(
        &p,
        &actor,
        &w,
        &json!({"action":"logs","resource":"api","log_offset":1}),
    )
    .await?;
    assert_eq!(logs["output"], "log");
    w["instance"] = json!("other");
    assert!(
        execute(&p, &actor, &w, &json!({"action":"status"}))
            .await
            .is_err()
    );
    server.abort();
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires loopback sockets"]
async fn reverse_connection_registration_is_single_use_and_revocable() -> Result<()> {
    let (p, dir, _) = fixture().await?;
    let actor = Actor::root();
    let socket = TcpListener::bind("127.0.0.1:0").await?;
    let origin = format!("http://{}", socket.local_addr()?);
    let router = routes().with_state(p.clone());
    let server = tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
    let ticket = enrollment::issue(&p, &actor, &json!({"name":"Demo"})).await?;
    let id = ticket["id"].as_str().unwrap();
    let key = ticket["token"].as_str().unwrap().to_owned();
    let path = dir.join("workspace.yaml");
    let ticket_path = dir.join("ticket");
    fs::write(&ticket_path, key)?;
    let reference = format!("file:{}", ticket_path.display());
    let agent = tokio::spawn(async move { join(&origin, &path, Some(&reference)).await });
    let status = json!({"action":"status"});
    let connected = || {
        timeout(Duration::from_secs(10), async {
            loop {
                if let Some(w) = p.db.get(RecordKind::Workspace, id).await.unwrap()
                    && let Ok(result) = execute(&p, &actor, &w, &status).await
                {
                    assert_eq!(result["profile"], "dev");
                    break w;
                }
                assert!(!agent.is_finished(), "agent exited early");
                sleep(Duration::from_millis(25)).await;
            }
        })
    };
    let w = connected().await?;
    assert!(
        enrollment::redeem(&p, ticket["token"].as_str().unwrap())
            .await
            .is_err()
    );
    super::connections::disconnect(&p, id);
    assert!(execute(&p, &actor, &w, &status).await.is_err());
    connected().await?;
    let result = execute(
        &p,
        &actor,
        &w,
        &json!({"action":"profile","next_profile":"test"}),
    )
    .await?;
    assert_eq!(result["profile"], "test");
    let command = json!({"action":"action","resource":"api","task":"slow","operation_id":id});
    let stop = async {
        while !dir.join("active").exists() {
            sleep(Duration::from_millis(10)).await;
        }
        assert!(super::cancel(id));
    };
    let (outcome, ()) = timeout(Duration::from_secs(3), async {
        tokio::join!(execute(&p, &actor, &w, &command), stop)
    })
    .await?;
    assert!(outcome.is_err() && !dir.join("forbidden").exists());
    assert!(!super::cancel(id));
    enrollment::revoke(&p, &actor, id).await?;
    assert!(execute(&p, &actor, &w, &status).await.is_err());
    agent.abort();
    server.abort();
    fs::remove_dir_all(dir)?;
    Ok(())
}
