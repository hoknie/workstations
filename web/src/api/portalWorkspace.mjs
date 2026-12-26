import { t } from "#i18n";

import {
  actionName,
  openStatuses,
  pathFor,
  portalKey,
  routeParts,
} from "#model/portal";

// This transport belongs to one viewer and one workspace for its entire lifetime.
// It translates the dashboard's request contract without sharing a manager key.
export function workspaceTransport({
  me,
  entry,
  api,
  go,
  refresh,
  ask,
  observe,
}) {
  const scope = portalKey(me, [entry.id, entry.organization_user]);
  const root = "/workspaces/" + encodeURIComponent(entry.id);
  const current = () =>
    routeParts(location.pathname)[1] === entry.id &&
    location.pathname.startsWith("/w/");
  function readRoute() {
    const [, , page, resource] = routeParts(location.pathname);
    const view = ["map", "environments"].includes(page) ? page : "list";
    return { view, resource: resource || null };
  }
  const visit = (view, id) =>
    go(pathFor(entry.id, view === "list" ? "resources" : view, id));
  function connect(_, receive) {
    const controller = new AbortController();
    const { signal } = controller;
    let watch, timer, profile, lastId;
    const send = (event) => {
      if (!signal.aborted && current()) receive(event);
    };
    const request = async (payload, id = crypto.randomUUID()) => {
      if (signal.aborted || !current()) throw Error(t("state.cancelled"));
      let { action, names = [], ...fields } = payload;
      if (
        action === "status" &&
        (fields.profile == null ||
          profile === undefined ||
          fields.profile === profile)
      ) {
        const data = await api(root, undefined, { signal, passive: true });
        profile = data.profile;
        return { ...data, portalScope: scope };
      }
      if (action === "unwatch") {
        watch = null;
        return {};
      }
      if (action === "cancel")
        return api(
          "/operations/" +
            encodeURIComponent(lastId || fields.operation) +
            "/cancel",
          {},
          { signal },
        );
      const resource = names.length === 1 ? names[0] : undefined;
      if (["runtime", "logs", "variables", "placement"].includes(action)) {
        const body = { ...fields, action, resource, names };
        if (action === "logs" && !fields.log_offset) watch = { body, id };
        return api(root + "/query", body, { signal });
      }
      if (action === "status") {
        action = "profile";
        fields.next_profile = fields.profile;
      }
      if (action === "up") action = "start";
      if (action === "down") action = "stop";
      if (action === "stop" && fields.force) action = "force_stop";
      const high =
        entry.criticality === "high" ||
        action === "force_stop" ||
        (action === "action" &&
          entry.actions?.[fields.task]?.risk === "high") ||
        names.length > 1 ||
        (!names.length && ["start", "restart", "stop"].includes(action));
      let confirm;
      if (high || action !== "start") {
        const answer = await ask({
          title: actionName(action),
          name: entry.name,
          targets: [...names, fields.task, fields.next_profile].filter(Boolean),
          high,
        });
        if (!answer || !current() || signal.aborted)
          throw Error(t("state.cancelled"));
        if (high) confirm = entry.name;
      }
      const body = {
        ...fields,
        action,
        resources: names,
        resource,
        expected_profile: profile,
        request_id: id,
        confirm,
      };
      let job,
        queued = false;
      try {
        job = await api(root + "/operations", body, { signal });
      } catch (e) {
        if (
          e.status !== 409 ||
          !(await ask({
            title: t("portal.workspaceBusy"),
            name: entry.name,
            queue: true,
          })) ||
          !current() ||
          signal.aborted
        )
          throw e;
        queued = true;
        job = await api(
          root + "/operations",
          { ...body, queue: true },
          { signal },
        );
      }
      lastId = job.id;
      if (!["bind", "profile"].includes(action))
        send({
          type: "started",
          id: lastId,
          requestId: id,
          action: payload.action,
          names,
          profile,
        });
      refresh();
      while (openStatuses.includes(job.status)) {
        if (
          job.status === "awaiting_approval" ||
          (queued && job.status === "pending")
        ) {
          if (action === "bind" || action === "profile")
            throw Error(actionName(job.status));
          return { output: actionName(job.status) };
        }
        await new Promise((resolve) => setTimeout(resolve, 1000));
        const operations = await api("/operations", undefined, {
          signal,
          passive: true,
        });
        job = operations.find((o) => o.id === lastId);
        if (!job) throw Error(t("state.unknown"));
      }
      refresh();
      if (job.status !== "succeeded")
        throw Error(job.error || actionName(job.status));
      if (action === "bind" || action === "profile" || action === "switch") {
        const data = await request({ action: "status" });
        send({ type: "status", data });
        if (action !== "switch") return data;
      }
      return job.result || { output: job.output };
    };
    const unsubscribe = observe((data) => {
      if (!data) return;
      profile = data.profile;
      send({ type: "status", data: { ...data, portalScope: scope } });
    });
    async function logs() {
      const job = watch;
      if (job) {
        try {
          const data = await api(root + "/query", job.body, {
            signal,
            passive: true,
          });
          if (watch === job) send({ type: "logs", data, id: job.id });
        } catch (e) {
          if (watch === job)
            send({ type: "logs", error: e.message, id: job.id });
        }
      }
      if (!signal.aborted)
        timer = setTimeout(logs, (me.intervals?.active || 2) * 1000);
    }
    queueMicrotask(() => send({ type: "ready", activity: [] }));
    logs();
    return {
      request,
      close() {
        controller.abort();
        clearTimeout(timer);
        unsubscribe();
      },
    };
  }
  return {
    scope,
    current,
    connect,
    readRoute,
    visit,
  };
}
