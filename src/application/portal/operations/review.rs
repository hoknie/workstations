use crate::portal::{
    Actor, Portal,
    audit_outcome::AuditOutcome,
    engine, now,
    visibility::{permits, redact},
};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::{OperationStatus as Status, ReviewAction, active};
use serde_json::{Value, json};
use workspaces::text;
impl Portal {
    pub(in crate::portal) async fn review_operation(
        &self,
        actor: &Actor,
        id: &str,
        action: ReviewAction,
        reason: &str,
    ) -> Result<Value> {
        let mut scheduler = self.scheduler.lock().await;
        let mut row = self
            .db
            .get(RecordKind::Operation, id)
            .await?
            .context("unknown operation")?;
        let workspace = text(&row["workspace"]).to_string();

        ensure!(
            active(&row["status"]) && actor.visible(&workspace),
            "operation unavailable"
        );
        let order = row["order"].as_u64().context("missing order")?;
        ensure!(
            scheduler
                .get(&workspace)
                .is_some_and(|queue| queue.contains(order)),
            "operation unavailable"
        );
        if action == portal_domain::ReviewAction::Approve {
            ensure!(
                row["status"] == Status::AwaitingApproval.as_ref()
                    && row["actor"] != actor.id
                    && permits(actor, &row, authorization::Action::Approve),
                "approval denied"
            );
            row["status"] = json!(Status::Pending);
            row["approver"] = json!(actor.id);
            row["comment"] = json!(reason.chars().take(500).collect::<String>());
        } else {
            ensure!(
                row["actor"] == actor.id || permits(actor, &row, authorization::Action::Cancel),
                "cancel denied"
            );
            if row["status"] == Status::Running.as_ref() {
                ensure!(engine::Cancellation::cancel(id), "cancellation unavailable");
                row["cancelling"] = json!(true);
            } else {
                row["status"] = json!(Status::Cancelled);
            }
        }
        self.audit(actor, action.as_ref(), id, AuditOutcome::Accepted)
            .await?;
        row["updated"] = json!(now());
        self.db.put(RecordKind::Operation, id, &row).await?;
        scheduler.set(&workspace, order, text(&row["status"]).parse()?);
        drop(scheduler);
        if row["status"] == Status::Cancelled.as_ref() {
            self.notify(
                text(&row["actor"]),
                &workspace,
                id,
                Status::Cancelled.as_ref(),
            )
            .await?;
        } else {
            let _ = self.lifecycle.events.send(());
        }
        Ok(redact(actor, row))
    }
}
