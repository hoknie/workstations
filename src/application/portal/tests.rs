use super::{Actor, Portal, backup, config, history, operations, registry, server};
use anyhow::Result;
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::{fs, time::Duration};
use uuid::Uuid;
use workspaces::text;

async fn fixture() -> Result<Portal> {
    let home = std::env::temp_dir().join(format!("test-portal-{}", Uuid::new_v4()));
    Portal::new(
        home.clone(),
        home.join("portal.yaml"),
        json!({"version":1,"workspace_edit":true,"backups":{"keep":1}}),
        false,
        "http://127.0.0.1:7320".into(),
    )
    .await
}

const WORKSPACE: &str = r#"
version: 1
scopes: {default: local, registry: {local: {type: local, read_only: false}}}
services:
  api:
    control:
      local:
        run: 'echo fixture'
        read_only: false
        actions:
          version: {name: Version, command: 'echo fixture'}
"#;

async fn register(p: &Portal, id: &str, approval: bool) -> Result<Value> {
    let path = p.home.join(format!("{id}.yaml"));
    fs::write(&path, WORKSPACE)?;
    registry::save(
        p,
        &Actor::root(),
        &json!({"path":path,"name":"Sandbox","id":id,"approval":approval}),
        true,
    )
    .await
}

#[tokio::test]
async fn aliases_relocation_privacy_and_encrypted_restore() -> Result<()> {
    let p = fixture().await?;
    let a = Actor::root();
    let _router = server::router(p.clone());
    let w = register(&p, "one", false).await?;
    assert!(w.get("path").is_none());
    register(&p, "two", false).await?;
    let file = p.home.join("one.yaml");
    let alias = p.home.join("alias.yaml");
    std::os::unix::fs::symlink(&file, &alias)?;
    let q = json!({"path":alias});
    assert!(registry::save(&p, &a, &q, true).await.is_err());
    fs::rename(file, p.home.join("new.yaml"))?;
    let q = json!({"path":p.home.join("new.yaml"),"id":"one"});
    assert!(registry::save(&p, &a, &q, false).await.is_err());
    registry::save(&p, &a, &q, true).await?;
    let meta = backup::create(&p).await?;
    let path = p.home.join(format!("backups/{}.wsb", text(&meta["id"])));
    assert!(!fs::read_to_string(&path)?.contains("Sandbox"));
    let broken = p.home.join("bad.wsb");
    fs::write(&broken, "bad")?;
    assert!(backup::restore(&p, &broken).await.is_err());
    registry::remove(&p, &a, "one").await?;
    backup::restore(&p, &path).await?;
    assert_eq!(registry::entries(&p).await?.len(), 2);
    assert_eq!(backup::list(&p)?.len(), 1);
    let other = fixture().await?;
    assert!(
        other
            .db
            .decrypt("test", &p.db.encrypt("test", b"hidden")?)
            .is_err()
    );
    fs::remove_dir_all(other.home)?;
    fs::remove_dir_all(p.home)?;
    Ok(())
}

#[tokio::test]
async fn editor_rejects_stale_writes_and_restores_version() -> Result<()> {
    let p = fixture().await?;
    let a = Actor::root();
    register(&p, "one", false).await?;
    let target = Some("one");
    let before = config::handle(&p, &a, target, false, None).await?;
    let edit =
        json!({"yaml":WORKSPACE.replace("echo fixture","echo next"),"revision":before["revision"]});
    let after = config::handle(&p, &a, target, false, Some(&edit)).await?;
    assert!(
        config::handle(&p, &a, target, false, Some(&edit))
            .await
            .is_err()
    );
    let history = config::handle(&p, &a, target, true, None).await?;
    assert!(!history.to_string().contains("echo fixture"));
    let restore = json!({"restore":before["revision"],"revision":after["revision"]});
    assert_eq!(
        config::handle(&p, &a, target, false, Some(&restore)).await?["revision"],
        before["revision"]
    );
    let settings = config::handle(&p, &a, None, false, None).await?;
    let escalation = json!({"revision":settings["revision"],"yaml":"version: 1\nusers: []"});
    assert!(
        config::handle(&p, &a, None, false, Some(&escalation))
            .await
            .is_err()
    );
    fs::remove_dir_all(p.home)?;
    Ok(())
}

#[tokio::test]
async fn approval_replay_and_queue_cancellation() -> Result<()> {
    let p = fixture().await?;
    let a = Actor::root();
    register(&p, "one", true).await?;
    let cmd = json!({"action":"action","task":"version","resource":"api","request_id":"retry"});
    let row = operations::submit(&p, &a, &p.token, "one", &cmd).await?;
    assert_eq!(row["status"], "awaiting_approval");
    let id = text(&row["id"]);
    assert_eq!(
        operations::submit(&p, &a, &p.token, "one", &cmd).await?["id"],
        id
    );
    assert!(
        operations::update(&p, &a, id, portal_domain::ReviewAction::Approve, &json!({}))
            .await
            .is_err()
    );
    let mut second = a.clone();
    second.id = "reviewer".into();
    operations::update(
        &p,
        &second,
        id,
        portal_domain::ReviewAction::Approve,
        &json!({}),
    )
    .await?;
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let result = p.db.get(RecordKind::Operation, id).await.unwrap().unwrap();
            if !portal_domain::active(&result["status"]) {
                assert_eq!(result["status"], "succeeded", "{result}");
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await?;
    register(&p, "two", false).await?;
    p.db.put(
        RecordKind::Operation,
        "busy",
        &json!({"workspace":"two","id":"busy","status":"running"}),
    )
    .await?;
    assert!(
        operations::submit(&p, &a, &p.token, "two", &cmd)
            .await
            .is_err()
    );
    let mut queued = cmd;
    queued["queue"] = json!(true);
    let row = operations::submit(&p, &a, &p.token, "two", &queued).await?;
    assert_eq!(
        operations::update(
            &p,
            &a,
            text(&row["id"]),
            portal_domain::ReviewAction::Cancel,
            &json!({})
        )
        .await?["status"],
        "cancelled"
    );
    operations::recover(&p).await?;
    assert_eq!(
        p.db.get(RecordKind::Operation, "busy").await?.unwrap()["status"],
        "unknown"
    );
    let bulk =
        json!({"workspaces":["one","two"],"action":"stop","confirm":"BULK","strategy":"stop"});
    assert_eq!(
        operations::bulk(&p, &a, &p.token, &bulk)
            .await?
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        operations::bulk(&p, &a, &p.token, &json!({}))
            .await
            .is_err()
    );
    fs::remove_dir_all(p.home)?;
    Ok(())
}

#[tokio::test]
async fn notifications_are_scoped_and_grouped() -> Result<()> {
    let p = fixture().await?;
    let a = Actor::root();
    for status in ["online", "offline", "offline", "online"] {
        history::observe(&p, &a, "one", status.parse()?).await?;
    }
    let rows = history::list(&p, &a, portal_domain::HistoryKind::Notifications).await?;
    assert_eq!(rows.as_array().unwrap().len(), 1);
    let id = text(&rows[0]["id"]);
    let mut second = a.clone();
    second.id = "other".into();
    assert!(history::mark(&p, &second, id).await.is_err());
    history::notify(&p, &second, "one", "job", "failed").await?;
    history::notify(&p, &a, "two", "job", "failed").await?;
    assert_eq!(history::mark_all(&p, &a).await?["updated"], 2);
    assert_eq!(history::mark_all(&p, &a).await?["updated"], 0);
    assert_eq!(history::mark_all(&p, &second).await?["updated"], 1);
    history::observe(&p, &a, "one", portal_domain::Availability::Offline).await?;
    assert_eq!(
        p.db.get(infrastructure::portal::RecordKind::Notifications, id)
            .await?
            .unwrap()["read"],
        false
    );
    assert_eq!(history::mark(&p, &a, id).await?["read"], true);
    fs::remove_dir_all(p.home)?;
    Ok(())
}
