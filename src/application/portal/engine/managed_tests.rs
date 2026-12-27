use super::{enrollment, managed, routes, tests::fixture};
use crate::portal::types::startup::PortalStartup;
use crate::portal::{Actor, Portal, PortalError, registry};
use anyhow::Result;
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use tokio::{
    net::TcpListener,
    time::{Duration, sleep, timeout},
};

async fn online(p: &Portal) -> Result<()> {
    timeout(Duration::from_secs(8), async {
        loop {
            let mut rows = [json!({"id":"a"})];
            managed::annotate(p, &mut rows).await;
            assert!(rows[0]["agent"].get("credential").is_none());
            if rows[0]["agent"]["online"] == true {
                break;
            }
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn refuses_untrusted_paths_and_secret_references() -> Result<()> {
    let (mut p, dir, entry) = fixture().await?;
    let actor = Actor::root();
    let mut q = json!({"url":"https://example.invalid","token":"join.fake","path":entry["path"]});
    assert!(p.connect_agent(&actor, "a", &q).await.is_err());
    p.configuration.team = false;
    assert!(p.connect_agent(&actor, "a", &q).await.is_err());
    p.db.put(RecordKind::Workspace, "a", &entry).await?;
    for token in ["file:/tmp/secret", "env:KEY", "device.abc", "code"] {
        q["token"] = json!(token);
        assert_eq!(
            p.connect_agent(&actor, "a", &q)
                .await
                .unwrap_err()
                .downcast_ref(),
            Some(&PortalError::InvalidJoinToken)
        );
    }
    assert!(p.db.list(RecordKind::AgentLink).await?.is_empty());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires loopback sockets"]
async fn personal_agent_registers_resumes_and_disconnects() -> Result<()> {
    let (team, dir, entry) = fixture().await?;
    let actor = Actor::root();
    let socket = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", socket.local_addr()?);
    let app = routes().with_state(team.clone());
    let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let ticket = enrollment::issue(&team, &actor, &json!({"name":"Demo"})).await?;
    let open = || {
        Portal::new(
            PortalStartup {
                home: dir.join("personal"),
                path: dir.join("portal.yaml"),
                cfg: json!({}),
                team: false,
            },
            String::new(),
        )
    };
    let personal = open().await?;
    personal.db.put(RecordKind::Workspace, "a", &entry).await?;
    let q = json!({"token":ticket["token"],"url":url,"path":"/not/the/workspace.yaml"});
    let result = personal.connect_agent(&actor, "a", &q).await?;
    assert_eq!(result["url"], url);
    assert!(result.get("credential").is_none());
    online(&personal).await?;
    assert!(personal.connect_agent(&actor, "a", &q).await.is_err());
    assert!(registry::remove(&personal, &actor, "a").await.is_err());
    let link = personal.db.get(RecordKind::AgentLink, "a").await?.unwrap();
    assert!(!link.to_string().contains(ticket["token"].as_str().unwrap()));
    assert_eq!(link["path"], entry["path"]);
    drop(personal);
    let personal = open().await?;
    managed::resume(&personal).await?;
    online(&personal).await?;
    let remote = team
        .db
        .get(RecordKind::Workspace, ticket["id"].as_str().unwrap())
        .await?
        .unwrap();
    let result = team
        .execute_workspace(&actor, &remote, &json!({"action":"status"}))
        .await?;
    assert_eq!(result["profile"], "dev");
    managed::disconnect(&personal, &actor, "a").await?;
    assert!(personal.agents.lock().await.is_empty());
    assert_eq!(
        personal.db.get(RecordKind::AgentLink, "a").await?,
        None::<Value>
    );
    assert_eq!(
        personal
            .connect_agent(&actor, "a", &q)
            .await
            .unwrap_err()
            .downcast_ref(),
        Some(&PortalError::InvalidJoinToken)
    );
    server.abort();
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
