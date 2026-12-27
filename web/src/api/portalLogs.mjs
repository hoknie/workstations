import { Op, SocketEvent } from "#model/operations";

export function portalLogs({ api, workspace, interval, send }) {
  const path = "/workspaces/" + encodeURIComponent(workspace) + "/query";
  let watch;
  function stop() {
    if (!watch) return;
    clearTimeout(watch.timer);
    watch.controller.abort();
    watch = null;
  }
  async function read(job, passive) {
    try {
      const data = await api(path, job.body, {
        signal: job.controller.signal,
        passive,
      });
      if (watch !== job) return;
      if (!passive) return data;
      send({ type: SocketEvent.Logs, id: job.id, data });
    } catch (error) {
      if (watch !== job) return;
      if ([401, 403, 404].includes(error.status)) stop();
      if (!passive) throw error;
      send({
        type: SocketEvent.Logs,
        id: job.id,
        error: error.cause ?? error.message,
      });
    } finally {
      if (watch === job)
        job.timer = setTimeout(() => read(job, true), interval);
    }
  }
  async function request({ action, names, profile, log_offset }, id) {
    if (action === Op.Unwatch) return stop();
    const body = {
      action: Op.Logs,
      resource: names[0],
      names,
      profile,
      expected_profile: profile,
      log_offset,
    };
    if (log_offset)
      return api(path, body, { signal: watch?.controller.signal });
    stop();
    watch = { id, body, controller: new AbortController() };
    return read(watch, false);
  }
  return { request, close: stop };
}
