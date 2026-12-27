use super::{job::Job, record::OperationRecord};

use crate::portal::{Actor, Portal, access, now, registry};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::{OperationFailure as Failure, OperationStatus as Status};
use serde_json::{Value, json};
use std::time::Duration;
use workspaces::text;

pub(super) async fn run(portal: Portal, job: Job) {
    if let Err(error) = process(&portal, &job).await {
        let cause = error
            .downcast_ref::<Failure>()
            .copied()
            .unwrap_or(Failure::StorageUnavailable);
        if fail(&portal, &job, cause).await.is_err() {
            // A failed terminal write must not let another command pass an unresolved job.
            eprintln!("Cannot persist operation failure for {} ({cause})", job.key);
        }
    }
}

async fn fail(portal: &Portal, job: &Job, cause: Failure) -> Result<()> {
    let mut scheduler = portal.scheduler.lock().await;
    let record = load(portal, job).await?;
    let mut row = record.row;
    if !record.status.active() {
        return Ok(());
    }
    let failure = if record.status == Status::Running {
        Failure::OutcomeUnknown
    } else {
        cause
    };
    let status = failure.status();
    row["status"] = json!(status);
    row["updated"] = json!(now());
    row["error"] = json!("Operation expired, changed or unavailable");
    portal.lifecycle.progress.project(&mut row, true);
    portal.db.put(RecordKind::Operation, &job.key, &row).await?;
    scheduler.set(&job.workspace, job.order, status);
    drop(scheduler);
    portal
        .record_audit(
            &record.actor,
            text(&row["action"]),
            &job.workspace,
            &format!("{failure}/{}", job.key),
        )
        .await?;
    portal
        .notify(&record.actor, &job.workspace, &job.key, status.as_ref())
        .await
}

async fn load(portal: &Portal, job: &Job) -> Result<OperationRecord> {
    OperationRecord::decode(
        portal
            .db
            .get(RecordKind::Operation, &job.key)
            .await?
            .context(Failure::StorageUnavailable)?,
    )
}

async fn revalidate(
    portal: &Portal,
    job: &Job,
    record: &OperationRecord,
) -> Result<(Actor, Value)> {
    let actor = access::authenticate(portal, &job.token)
        .await
        .context(Failure::SessionExpired)?;
    ensure!(record.actor == actor.id, Failure::AccessDenied);
    let entry = registry::entry(portal, &actor, &job.workspace)
        .await
        .context(Failure::AccessDenied)?;
    let revision = super::admission::revision(&entry)
        .await
        .context(Failure::ConfigurationChanged)?;
    ensure!(record.revision == revision, Failure::ConfigurationChanged);
    portal_domain::validate_request(&entry, &job.command, actor.recent())
        .context(Failure::AccessDenied)?;
    portal
        .preflight_workspace(&actor, &entry, &job.command)
        .await
        .map_err(super::admission::classify)?;
    Ok((actor, entry))
}

async fn process(portal: &Portal, job: &Job) -> Result<()> {
    let expires = job.created.saturating_add(
        portal.configuration.cfg["queue_ttl"]
            .as_i64()
            .unwrap_or(900),
    );
    let (actor, entry, mut record, batch) = loop {
        let scheduler = portal.scheduler.lock().await;
        let Some(queue) = scheduler.get(&job.workspace) else {
            return Ok(());
        };
        if !queue.contains(job.order) {
            return Ok(());
        }
        let remaining = expires.saturating_sub(now());
        ensure!(remaining > 0, Failure::QueueExpired);
        if !queue.ready(job.order) {
            let mut signal = queue.subscribe();
            drop(scheduler);
            let _ = tokio::time::timeout(Duration::from_secs(remaining as u64), signal.changed())
                .await
                .context(Failure::QueueExpired)?;
            continue;
        }
        // Pending still permits cancellation while network and file checks run.
        drop(scheduler);
        let snapshot = load(portal, job).await?;
        if snapshot.status != Status::Pending {
            return Ok(());
        }
        let (actor, entry) = revalidate(portal, job, &snapshot).await?;
        let mut scheduler = portal.scheduler.lock().await;
        if !scheduler
            .get(&job.workspace)
            .is_some_and(|q| q.ready(job.order))
        {
            continue;
        }
        let mut record = load(portal, job).await?;
        if record.status != Status::Pending {
            return Ok(());
        }
        ensure!(now() < expires, Failure::QueueExpired);
        record.status = Status::Running;
        record.row["status"] = json!(record.status);
        record.row["started"] = json!(now());
        portal
            .db
            .put(RecordKind::Operation, &job.key, &record.row)
            .await?;
        scheduler
            .startup
            .begin(&job.workspace, job.order, &record.row);
        scheduler.set(&job.workspace, job.order, record.status);
        let batch = scheduler
            .get(&job.workspace)
            .and_then(|q| q.batch(job.order));
        break (actor, entry, record, batch);
    };
    let outcome = portal
        .dispatch_workspace(
            &actor,
            &entry,
            &job.command,
            crate::portal::engine::Mode::Execute(batch),
        )
        .await
        .map_err(|error| {
            error
                .downcast_ref::<Failure>()
                .copied()
                .unwrap_or(Failure::ExecutionFailed)
        });
    let mut scheduler = portal.scheduler.lock().await;
    let cancelling = load(portal, job).await?.row["cancelling"] == true;
    record.complete(
        portal_domain::OperationResult::finish(outcome, cancelling),
        now(),
    );
    let status = record.status;
    let mut row = record.row;
    portal.lifecycle.progress.project(&mut row, true);
    portal.db.put(RecordKind::Operation, &job.key, &row).await?;
    scheduler.set(&job.workspace, job.order, status);
    drop(scheduler);
    if portal
        .audit(
            &actor,
            text(&row["action"]),
            &job.workspace,
            &format!("{status}/{}", job.key),
        )
        .await
        .is_err()
    {
        eprintln!("Cannot audit operation {}", job.key);
    }
    if portal
        .notify(&actor.id, &job.workspace, &job.key, status.as_ref())
        .await
        .is_err()
    {
        eprintln!("Cannot notify about operation {}", job.key);
    }
    Ok(())
}
