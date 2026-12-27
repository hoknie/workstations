import { serverMessage, t } from "#i18n";

import { cleanOutput } from "#model/logs";
import { JobStage, Op } from "#model/operations";

export function resourceSucceeded(action, stage) {
  return (
    stage === JobStage.Done ||
    (stage === JobStage.Stopped && action === Op.Stop) ||
    (stage === JobStage.Running &&
      [Op.Up, Op.Start, Op.Restart].includes(action))
  );
}

export function resourceFinished(action, stage) {
  return (
    resourceSucceeded(action, stage) ||
    [JobStage.Failed, JobStage.Cancelled, JobStage.Skipped].includes(stage)
  );
}

export const actions = {
  [Op.Up]: "state.starting",
  [Op.Restart]: "state.restarting",
  [Op.Stop]: "state.stopping",
  [Op.Switch]: "common.switchProfile",
  [Op.Down]: "common.stoppingStack",
  [Op.Action]: "portal.action",
};
// Store message keys separately from user-supplied names and profile IDs.
export function formatTitle(title) {
  if (typeof title === "string") return title;
  const label = title.name || t(title.key);
  const subject = title.profiles
    ? title.profiles.map((id) => id || t("common.default")).join(" -> ")
    : title.target || t("common.entireStack");
  return label + " - " + subject;
}

export function operation(event) {
  const state = {
    ...event,
    events: [],
    resources: new Map(),
    title: {
      key: actions[event.action] || event.action,
      target: event.names?.join(", "),
      profiles:
        event.action === Op.Switch && event.nextProfile != null
          ? [event.profile, event.nextProfile]
          : undefined,
    },
  };
  return append(state, event.events || []);
}
export function append(state, events) {
  const resources = new Map(state.resources);
  let latest = state.latest;
  for (const e of events) {
    if (e.resource && e.stage !== JobStage.Log) {
      resources.set(e.resource, e);
      if (e.stage !== JobStage.Queued) latest = e;
    }
  }
  return {
    ...state,
    latest,
    resources,
    events: state.events.concat(events),
  };
}

export function namedOperation(job, titles) {
  if (!job) return job;
  const label = (id) => (Object.hasOwn(titles, id) ? titles[id] : id);
  const target = job.names?.length
    ? job.names.map(label).join(", ")
    : job.title.target;
  function diagnostic(error) {
    if (!error?.params) return error;
    const params = { ...error.params };
    for (const key of ["consumer", "context", "resource", "dependency"])
      if (params[key]) params[key] = label(params[key]);
    const mapped = { ...error, params };
    if (error.cause) mapped.cause = diagnostic(error.cause);
    return mapped;
  }
  return {
    ...job,
    label,
    title: { ...job.title, target },
    error: diagnostic(job.error),
  };
}

export function operationOutput(job) {
  if (!job.summary) return job.output;
  return job.summary
    .map(
      ({ resource, message, output }) =>
        (job.label?.(resource) ?? resource) +
        " - " +
        (message ? serverMessage(message) : cleanOutput(output)),
    )
    .join("\n");
}

export function taskTitle(job, data) {
  // A resumed operation can arrive before the first workspace snapshot.
  return job?.action === Op.Action &&
    job.task &&
    data &&
    data.profile === job.profile
    ? data.services
        .find((s) => s.name === job.names[0])
        ?.actions?.find((task) => task.id === job.task)?.name
    : null;
}
