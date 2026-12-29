use super::{enrollment, join, routes, tests::fixture};
use crate::portal::Actor;
use anyhow::Result;
use axum::{
    Json, Router,
    http::HeaderMap,
    routing::{get, post},
};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::{fs, time::Duration};
use tokio::{
    net::TcpListener,
    time::{sleep, timeout},
};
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
        assert!(matches!(
            h["x-workstation-states"].to_str().unwrap(),
            "0" | "1"
        ));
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
    let mut w = json!({"id":"a","url":origin,"token":p.save_secret("secret").await?});
    let snapshot = p
        .execute_workspace(&actor, &w, &json!({"action":"status"}))
        .await?;
    assert_eq!(snapshot["version"], "2.0");
    assert!(!snapshot.to_string().contains("never"));
    let logs = p
        .execute_workspace(
            &actor,
            &w,
            &json!({"action":"logs","resource":"api","log_offset":1}),
        )
        .await?;
    assert_eq!(logs["output"], "log");
    assert!(logs["internal"].is_null());
    assert!(
        p.preflight_workspace(
            &actor,
            &w,
            &json!({"action":"start","resource":"api","expected_profile":"other"})
        )
        .await
        .is_err()
    );
    assert!(
        p.preflight_workspace(&actor, &w, &json!({"action":"bind","resource":"api"}))
            .await
            .is_err()
    );
    w["token"] = json!(p.save_secret("future").await?);
    assert!(
        p.execute_workspace(&actor, &w, &json!({"action":"status"}))
            .await
            .is_err()
    );
    w["token"] = json!(p.save_secret("legacy").await?);
    let logs = p
        .execute_workspace(
            &actor,
            &w,
            &json!({"action":"logs","resource":"api","log_offset":1}),
        )
        .await?;
    assert_eq!(logs["output"], "log");
    w["instance"] = json!("other");
    assert!(
        p.execute_workspace(&actor, &w, &json!({"action":"status"}))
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
                    && let Ok(result) = p.execute_workspace(&actor, &w, &status).await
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
    assert!(p.execute_workspace(&actor, &w, &status).await.is_err());
    connected().await?;
    let result = p
        .execute_workspace(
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
        assert!(super::Cancellation::cancel(id));
    };
    let (outcome, ()) = timeout(Duration::from_secs(3), async {
        tokio::join!(p.execute_workspace(&actor, &w, &command), stop)
    })
    .await?;
    assert!(outcome.is_err() && !dir.join("forbidden").exists());
    assert!(!super::Cancellation::cancel(id));
    enrollment::revoke(&p, &actor, id).await?;
    assert!(p.execute_workspace(&actor, &w, &status).await.is_err());
    agent.abort();
    server.abort();
    fs::remove_dir_all(dir)?;
    Ok(())
}
