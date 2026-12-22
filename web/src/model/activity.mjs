import { messages } from "#i18n/messages";

// Older summaries contain a preformatted title.
function validTitle(title) {
  return (
    typeof title === "string" ||
    (title &&
      (typeof title.key === "string" ||
        (typeof title.name === "string" && title.name.length > 0)) &&
      (title.name == null || typeof title.name === "string") &&
      (title.target == null || typeof title.target === "string") &&
      (title.profiles == null ||
        (Array.isArray(title.profiles) &&
          title.profiles.length === 2 &&
          title.profiles.every((id) => id == null || typeof id === "string"))))
  );
}

export const activityLimit = 15;

// A command may finish through both its broadcast and the caller's reply.
export function recordActivity(items, job, now) {
  if (!job?.complete) return items;
  const previous = items.find((item) => item.id === job.id);
  return [
    { ...job, finishedAt: previous?.finishedAt ?? now },
    ...items.filter((item) => item.id !== job.id),
  ].slice(0, activityLimit);
}

// Persist only declared diagnostic fields. Logs, arbitrary error strings and
// command output stay in memory. Apply the same checks to browser storage.
const parameters = {
  missing_variable: ["variable"],
  missing_workspace: ["path"],
  invalid_dotenv: ["path"],
  unknown_resource: ["name"],
  unknown_scope: ["scope"],
  unknown_profile: ["profile"],
  unknown_control: ["control"],
  unknown_connection: ["connection"],
  resource_in_use: ["consumer"],
  dependency_cycle: ["name"],
  unresolved_dependency: ["dependency"],
  ps_failed: ["pid"],
  private_directory: ["path"],
  snapshot_bind: ["address"],
  remote_scope_unavailable: ["scope"],
  not_published: ["resource", "scope"],
  dependency_unhealthy: ["resource"],
  dependency_unavailable: ["resource"],
  control_unavailable: ["method", "scope", "mode"],
  dependency_not_ready: ["condition"],
  command_failed: ["command", "exit_code"],
  command_signalled: ["command", "signal"],
  operation_denied: ["operation"],
  cleanup_failed: ["resources"],
  readiness_check: ["attempt", "total", "state", "health"],
  before_start: ["step", "total"],
  after_start: ["step", "total"],
  before_stop: ["step", "total"],
};

function diagnostic(value, depth = 0) {
  if (
    depth >= 8 ||
    typeof value?.code !== "string" ||
    !Object.hasOwn(messages, value.code)
  )
    return;
  const { code, params } = value;
  if (!params || typeof params !== "object" || Array.isArray(params)) return;
  const saved = { code, params: {} };
  for (const field of parameters[code] ?? []) {
    const param = params[field];
    if (typeof param !== "string" && !Number.isFinite(param)) return;
    saved.params[field] = param;
  }
  if (typeof params.context === "string") saved.params.context = params.context;
  const cause = diagnostic(value.cause, depth + 1);
  if (cause) saved.cause = cause;
  return saved;
}

function storedStage([name, event]) {
  const error = event.stage === "failed" && diagnostic(event.message);
  return error ? [name, event.stage, error] : [name, event.stage];
}

export function serializeActivity(items) {
  return JSON.stringify(
    items.map(
      ({ id, title, profile, finishedAt, error, cancelled, resources }) => ({
        id,
        title,
        profile,
        finishedAt,
        failed: Boolean(error),
        error: diagnostic(error),
        cancelled: Boolean(cancelled),
        stages: Array.from(resources, storedStage),
      }),
    ),
  );
}

export function restoreActivity(raw) {
  try {
    return JSON.parse(raw || "[]")
      .slice(0, activityLimit)
      .map((entry) => {
        if (
          typeof entry.id !== "string" ||
          !validTitle(entry.title) ||
          !Number.isFinite(entry.finishedAt) ||
          !Number.isFinite(new Date(entry.finishedAt).getTime()) ||
          !entry.stages.every(
            ([name, stage]) =>
              typeof name === "string" && typeof stage === "string",
          )
        )
          throw new Error("Invalid history entry");
        const resources = new Map();
        const events = [];
        for (const [resource, stage, error] of entry.stages) {
          const event = { resource, stage };
          const message = stage === "failed" && diagnostic(error);
          if (message) {
            event.message = message;
            events.push(event);
          }
          resources.set(resource, event);
        }
        return {
          id: entry.id,
          title: entry.title,
          finishedAt: entry.finishedAt,
          profile: typeof entry.profile === "string" ? entry.profile : "",
          cancelled: entry.cancelled === true,
          error:
            diagnostic(entry.error) ??
            (entry.failed ? "Error details were not saved." : null),
          resources,
          events,
          complete: true,
          restored: true,
        };
      });
  } catch {
    return [];
  }
}
