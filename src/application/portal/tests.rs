use super::{Actor, Portal, backup, history, registry, server};

use crate::portal::types::config_request::ConfigRequest;
use crate::portal::types::startup::PortalStartup;
use anyhow::Result;
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::fs;
use uuid::Uuid;
use workspaces::text;

pub(super) async fn fixture() -> Result<Portal> {
    let home = std::env::temp_dir().join(format!("test-portal-{}", Uuid::new_v4()));
    Portal::new(
        PortalStartup {
            home: home.clone(),
            path: home.join("portal.yaml"),
            cfg: json!({"version":1,"workspace_edit":true,"backups":{"keep":1}}),
            team: false,
        },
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

pub(super) async fn register(p: &Portal, id: &str, approval: bool) -> Result<Value> {
    let path = p.configuration.home.join(format!("{id}.yaml"));
    fs::write(&path, WORKSPACE)?;
    p.save_workspace(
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
    let file = p.configuration.home.join("one.yaml");
    let alias = p.configuration.home.join("alias.yaml");
    std::os::unix::fs::symlink(&file, &alias)?;
    let q = json!({"path":alias});
    assert!(p.save_workspace(&a, &q, true).await.is_err());
    fs::rename(file, p.configuration.home.join("new.yaml"))?;
    let q = json!({"path":p.configuration.home.join("new.yaml"),"id":"one"});
    assert!(p.save_workspace(&a, &q, false).await.is_err());
    p.save_workspace(&a, &q, true).await?;
    let meta = backup::create(&p).await?;
    let path = p
        .configuration
        .home
        .join(format!("backups/{}.wsb", text(&meta["id"])));
    assert!(!fs::read_to_string(&path)?.contains("Sandbox"));
    let broken = p.configuration.home.join("bad.wsb");
    fs::write(&broken, "bad")?;
    assert!(backup::restore(&p, &broken).await.is_err());
    registry::remove(&p, &a, "one").await?;
    backup::restore(&p, &path).await?;
    assert_eq!(registry::entries(&p).await?.len(), 2);
    assert_eq!(backup::list(&p).await?.len(), 1);
    let other = fixture().await?;
    assert!(
        other
            .db
            .decrypt("test", &p.db.encrypt("test", b"hidden")?)
            .is_err()
    );
    fs::remove_dir_all(other.configuration.home)?;
    fs::remove_dir_all(p.configuration.home)?;
    Ok(())
}

#[tokio::test]
async fn editor_rejects_stale_writes_and_restores_version() -> Result<()> {
    let p = fixture().await?;
    let a = Actor::root();
    register(&p, "one", false).await?;
    let target = Some("one");
    let before = p.configure(&a, target, ConfigRequest::Read).await?;
    let edit =
        json!({"yaml":WORKSPACE.replace("echo fixture","echo next"),"revision":before["revision"]});
    let after = p.configure(&a, target, ConfigRequest::Edit(&edit)).await?;
    assert!(
        p.configure(&a, target, ConfigRequest::Edit(&edit))
            .await
            .is_err()
    );
    let history = p.configure(&a, target, ConfigRequest::History).await?;
    assert!(!history.to_string().contains("echo fixture"));
    let restore = json!({"restore":before["revision"],"revision":after["revision"]});
    assert_eq!(
        p.configure(&a, target, ConfigRequest::Edit(&restore))
            .await?["revision"],
        before["revision"]
    );
    let settings = p.configure(&a, None, ConfigRequest::Read).await?;
    let escalation = json!({"revision":settings["revision"],"yaml":"version: 1\nusers: []"});
    assert!(
        p.configure(&a, None, ConfigRequest::Edit(&escalation))
            .await
            .is_err()
    );
    fs::remove_dir_all(p.configuration.home)?;
    Ok(())
}

#[tokio::test]
async fn notifications_are_scoped_and_grouped() -> Result<()> {
    let p = fixture().await?;
    let a = Actor::root();
    for status in ["online", "offline", "offline", "online"] {
        p.observe_workspace(&a, "one", status.parse()?).await?;
    }
    let rows = history::list(&p, &a, portal_domain::HistoryKind::Notifications).await?;
    assert_eq!(rows.as_array().unwrap().len(), 1);
    let id = text(&rows[0]["id"]);
    let mut second = a.clone();
    second.id = "other".into();
    assert!(history::mark(&p, &second, id).await.is_err());
    p.notify(&second.id, "one", "job", "failed").await?;
    p.notify(&a.id, "two", "job", "failed").await?;
    assert_eq!(history::mark_all(&p, &a).await?["updated"], 2);
    assert_eq!(history::mark_all(&p, &a).await?["updated"], 0);
    assert_eq!(history::mark_all(&p, &second).await?["updated"], 1);
    p.observe_workspace(&a, "one", portal_domain::Availability::Offline)
        .await?;
    assert_eq!(
        p.db.get(RecordKind::Notifications, id).await?.unwrap()["read"],
        false
    );
    assert_eq!(history::mark(&p, &a, id).await?["read"], true);
    fs::remove_dir_all(p.configuration.home)?;
    Ok(())
}

#[tokio::test]
async fn notification_pages_filter_before_slicing_and_clear_only_visible_history() -> Result<()> {
    use portal_domain::{NotificationFilter as Filter, OperationStatus as Status};
    let p = fixture().await?;
    let a = Actor::root();
    let mut other = a.clone();
    other.id = "other".into();
    p.notify(&other.id, "one", "private", Status::Failed.as_ref())
        .await?;
    assert_eq!(history::clear_notifications(&p, &a).await?["removed"], 0);
    for n in 0..41 {
        let status = if n % 2 == 0 {
            Status::Failed
        } else {
            Status::Succeeded
        };
        p.notify(&a.id, "one", &n.to_string(), status.as_ref())
            .await?;
    }
    let first = p.notification_page(&a, Filter::All, 0).await?;
    assert_eq!(first["total"], 41);
    assert_eq!(first["unread"]["one"], 41);
    assert_eq!(first["items"].as_array().unwrap().len(), 10);
    let mut seen = std::collections::HashSet::new();
    for offset in [0, 10, 20] {
        let page = p.notification_page(&a, Filter::Errors, offset).await?;
        assert_eq!(page["total"], 21);
        assert_eq!(page["revision"], first["revision"]);
        for row in page["items"].as_array().unwrap() {
            assert_eq!(row["message"], "one: failed");
            assert!(seen.insert(text(&row["id"]).to_owned()));
        }
    }
    assert_eq!(seen.len(), 21);
    let id = text(&first["items"][0]["id"]);
    history::mark(&p, &a, id).await?;
    let page = p.notification_page(&a, Filter::Unread, 0).await?;
    assert_eq!(page["total"], 40);
    assert_ne!(page["revision"], first["revision"]);
    assert_eq!(history::clear_notifications(&p, &a).await?["removed"], 41);
    assert!(history::mark(&p, &a, id).await.is_err());
    assert_eq!(p.notification_page(&a, Filter::All, 0).await?["total"], 0);
    assert_eq!(
        p.notification_page(&other, Filter::All, 0).await?["total"],
        1
    );
    fs::remove_dir_all(p.configuration.home)?;
    Ok(())
}
