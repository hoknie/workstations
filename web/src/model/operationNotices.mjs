import { resourceSucceeded } from "#model/operation";
import { JobStage, JobStatus, Op, WaitKind } from "#model/operations";
import { openStatuses } from "#model/portal";
import { can } from "#model/workspace";

export function logService(entry, profile, name) {
  if (!entry?.data || entry.offline || entry.data.profile !== profile) return;
  return entry.services.find(
    (service) => service.name === name && can(service, Op.Logs),
  );
}

export function operationNotices(operations, notifications, viewer) {
  const byNotice = new Map();
  const active = [];
  const completed = new Set(notifications.map((n) => n.id));
  for (const job of operations) {
    if (job.actor !== viewer) continue;
    const id = job.actor + ":" + job.id;
    if (openStatuses.includes(job.status)) {
      if (!completed.has(id)) active.push(job);
    } else byNotice.set(id, job);
  }
  return { active, byNotice };
}

function waitDetails(wait, titles) {
  if (!Object.values(WaitKind).includes(wait?.kind)) return;
  if (
    wait.kind === WaitKind.Slot &&
    !(Number.isInteger(wait.limit) && wait.limit > 0)
  )
    return;
  const resources = Array.isArray(wait.resources)
    ? wait.resources
        .filter((id) => typeof id === "string")
        .map((id) => titles.get(id) || id)
    : [];
  return { kind: wait.kind, limit: wait.limit, resources };
}

export function resourceWaits(active, entry) {
  const waits = new Map();
  for (const job of active) {
    if (
      job.workspace !== entry.id ||
      job.profile !== entry.data?.profile ||
      !job.waits
    )
      continue;
    for (const row of noticeProgress(job, entry).rows) {
      if (row.wait) waits.set(row.name, row.wait);
    }
  }
  return waits;
}

export function noticeProgress(job, entry) {
  const names = job.resources?.length
    ? job.resources
    : job.resource
      ? [job.resource]
      : [];
  const live = openStatuses.includes(job.status);
  const titles = new Map(entry?.services?.map((s) => [s.name, s.title]));
  const rows = names.map((name) => {
    const value = Object.hasOwn(job.progress ?? {}, name)
      ? job.progress[name]
      : undefined;
    const stage = Object.values(JobStage).includes(value) ? value : undefined;
    const done = resourceSucceeded(job.action, stage);
    return {
      name,
      title: titles.get(name) || name,
      wait:
        live && !done && !job.cancelling && Object.hasOwn(job.waits ?? {}, name)
          ? waitDetails(job.waits[name], titles)
          : undefined,
      done: job.status === JobStatus.Succeeded || done,
      stage: live
        ? (stage ?? JobStage.Queued)
        : done || stage === JobStage.Failed
          ? stage
          : job.status === JobStatus.Succeeded
            ? JobStage.Done
            : job.status === JobStatus.Cancelled
              ? JobStage.Cancelled
              : stage === JobStage.Queued
                ? JobStage.Skipped
                : undefined,
    };
  });
  return { live, rows, count: rows.filter((row) => row.done).length };
}
