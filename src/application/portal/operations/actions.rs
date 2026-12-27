use crate::portal::{Actor, Portal, audit_event::AuditEvent, now};
use anyhow::Result;
use infrastructure::portal::RecordKind;
use portal_domain::{OperationStatus as Status, active};
use serde_json::json;
use workspaces::text;
pub(crate) async fn recover(portal: &Portal) -> Result<()> {
    let mut scheduler = portal.scheduler.lock().await;
    let rows = portal.db.list(RecordKind::Operation).await?;
    scheduler.recover(
        rows.iter()
            .filter_map(|row| row["order"].as_u64())
            .max()
            .unwrap_or_default(),
    );
    for mut row in rows {
        if active(&row["status"]) {
            let status = text(&row["status"]).parse::<Status>()?.recovered();
            row["status"] = json!(status);
            row["updated"] = json!(now());
            portal
                .db
                .put(RecordKind::Operation, text(&row["id"]), &row)
                .await?;
            portal
                .audit(
                    &Actor::root(),
                    AuditEvent::Reconcile,
                    text(&row["id"]),
                    status.as_ref(),
                )
                .await?;
        }
    }
    Ok(())
}
