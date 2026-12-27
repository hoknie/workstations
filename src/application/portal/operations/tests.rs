use crate::portal::{
    Actor, Caller, operations,
    tests::{fixture, register},
};
use anyhow::Result;
use infrastructure::portal::RecordKind;
use serde_json::json;
use std::{fs, time::Duration};
use workspaces::text;
#[tokio::test]
async fn approval_replay_and_queue_cancellation() -> Result<()> {
    let p = fixture().await?;
    let a = Actor::root();
    register(&p, "one", true).await?;
    let cmd = json!({"action":"action","task":"version","resource":"api","request_id":"retry"});
    let row = operations::submit(
        Caller {
            portal: &p,
            actor: &a,
            token: &p.configuration.token,
        },
        "one",
        &cmd,
    )
    .await?;
    assert_eq!(row["status"], "awaiting_approval");
    let id = text(&row["id"]);
    assert_eq!(
        operations::submit(
            Caller {
                portal: &p,
                actor: &a,
                token: &p.configuration.token
            },
            "one",
            &cmd
        )
        .await?["id"],
        id
    );
    assert!(
        p.review_operation(&a, id, portal_domain::ReviewAction::Approve, "")
            .await
            .is_err()
    );
    let mut second = a.clone();
    second.id = "reviewer".into();
    p.review_operation(&second, id, portal_domain::ReviewAction::Approve, "")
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
    p.scheduler
        .lock()
        .await
        .set("two", 0, portal_domain::OperationStatus::Running);
    p.db.put(
        RecordKind::Operation,
        "busy",
        &json!({"workspace":"two","id":"busy","status":"running"}),
    )
    .await?;
    assert!(
        operations::submit(
            Caller {
                portal: &p,
                actor: &a,
                token: &p.configuration.token
            },
            "two",
            &cmd
        )
        .await
        .is_err()
    );
    let mut queued = cmd;
    queued["queue"] = json!(true);
    let row = operations::submit(
        Caller {
            portal: &p,
            actor: &a,
            token: &p.configuration.token,
        },
        "two",
        &queued,
    )
    .await?;
    assert_eq!(
        p.review_operation(
            &a,
            text(&row["id"]),
            portal_domain::ReviewAction::Cancel,
            ""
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
        operations::bulk(
            Caller {
                portal: &p,
                actor: &a,
                token: &p.configuration.token
            },
            &bulk
        )
        .await?
        .as_array()
        .unwrap()
        .len(),
        1
    );
    assert!(
        operations::bulk(
            Caller {
                portal: &p,
                actor: &a,
                token: &p.configuration.token
            },
            &json!({})
        )
        .await
        .is_err()
    );
    fs::remove_dir_all(p.configuration.home)?;
    Ok(())
}

#[tokio::test]
async fn changed_revision_and_invalid_session_never_start() -> Result<()> {
    for changed in [true, false] {
        let portal = fixture().await?;
        register(&portal, "one", true).await?;
        let actor = Actor::root();
        let command = json!({"action":"action","task":"version","resource":"api"});
        let token = if changed {
            portal.configuration.token.as_str()
        } else {
            "expired"
        };
        let row = operations::submit(
            Caller {
                portal: &portal,
                actor: &actor,
                token,
            },
            "one",
            &command,
        )
        .await?;
        let key = text(&row["id"]);
        if changed {
            let mut entry = portal.db.get(RecordKind::Workspace, "one").await?.unwrap();
            entry["name"] = json!("Moved");
            portal.db.put(RecordKind::Workspace, "one", &entry).await?;
        }
        let mut reviewer = Actor::root();
        reviewer.id = "reviewer".into();
        portal
            .review_operation(&reviewer, key, portal_domain::ReviewAction::Approve, "")
            .await?;
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let stored = portal
                    .db
                    .get(RecordKind::Operation, key)
                    .await
                    .unwrap()
                    .unwrap();
                if !portal_domain::active(&stored["status"]) {
                    assert_eq!(stored["status"], "failed");
                    assert!(stored.get("started").is_none());
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await?;
        fs::remove_dir_all(portal.configuration.home)?;
    }
    Ok(())
}
