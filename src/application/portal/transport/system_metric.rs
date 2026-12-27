use super::super::{Portal, now, registry};
use anyhow::Result;
use infrastructure::portal::RecordKind;
use portal_domain::OperationStatus;
use serde_json::{Value, json};

#[derive(Clone, Copy, strum::AsRefStr, strum::VariantArray)]
#[strum(serialize_all = "snake_case")]
pub(in crate::portal) enum SystemMetric {
    Version,
    Protocol,
    Uptime,
    Database,
    Workspaces,
    Operations,
    Running,
    Queued,
    Subscriptions,
}

impl SystemMetric {
    pub const COUNTERS: [Self; 6] = [
        Self::Uptime,
        Self::Workspaces,
        Self::Operations,
        Self::Running,
        Self::Queued,
        Self::Subscriptions,
    ];

    pub async fn snapshot(p: &Portal) -> Result<Value> {
        let ops = p.db.list(RecordKind::Operation).await?;
        let count = |status: OperationStatus| {
            ops.iter()
                .filter(|row| row["status"] == status.as_ref())
                .count()
        };
        Ok(json!({
            (Self::Version.as_ref()): env!("CARGO_PKG_VERSION"),
            (Self::Protocol.as_ref()): 1,
            (Self::Uptime.as_ref()): now() - p.lifecycle.started,
            (Self::Database.as_ref()): if p.db.postgres { "PostgreSQL" } else { "SQLite" },
            (Self::Workspaces.as_ref()): registry::entries(p).await?.len(),
            (Self::Operations.as_ref()): ops.len(),
            (Self::Running.as_ref()): count(OperationStatus::Running),
            (Self::Queued.as_ref()): count(OperationStatus::Pending),
            (Self::Subscriptions.as_ref()): p.lifecycle.events.receiver_count(),
        }))
    }
}
