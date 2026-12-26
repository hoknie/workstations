import { t } from "#i18n";

import { View } from "#model/appearance";
import { JobStatus, Op, SocketEvent } from "#model/operations";
import {
  actionName,
  openStatuses,
  pathFor,
  portalKey,
  routeParts,
} from "#model/portal";
import { PortalPage, Risk } from "#model/portalTypes";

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
    const view = [View.Map, View.Environments].includes(page)
      ? page
      : View.List;
    return { view, resource: resource || null };
  }
  const visit = (view, id) =>
    go(pathFor(entry.id, view === View.List ? PortalPage.Resources : view, id));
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
        action === Op.Status &&
        (fields.profile == null ||
          profile === undefined ||
          fields.profile === profile)
      ) {
        const data = await api(root, undefined, { signal, passive: true });
        profile = data.profile;
        return { ...data, portalScope: scope };
      }
      if (action === Op.Unwatch) {
        watch = null;
        return {};
      }
      if (action === Op.Cancel)
        return api(
          "/operations/" +
            encodeURIComponent(lastId || fields.operation) +
            "/cancel",
          {},
          { signal },
        );
      const resource = names.length === 1 ? names[0] : undefined;
      if ([Op.Runtime, Op.Logs, Op.Variables, Op.Placement].includes(action)) {
        const body = { ...fields, action, resource, names };
        if (action === Op.Logs && !fields.log_offset) watch = { body, id };
        return api(root + "/query", body, { signal });
      }
      if (action === Op.Status) {
        action = Op.Profile;
        fields.next_profile = fields.profile;
      }
      if (action === Op.Up) action = Op.Start;
      if (action === Op.Down) action = Op.Stop;
      if (action === Op.Stop && fields.force) action = Op.ForceStop;
      const high =
        entry.criticality === Risk.High ||
        action === Op.ForceStop ||
        (action === Op.Action &&
          entry.actions?.[fields.task]?.risk === Risk.High) ||
        names.length > 1 ||
        (!names.length && [Op.Start, Op.Restart, Op.Stop].includes(action));
      let confirm;
      if (high || ![Op.Start, Op.Stop, Op.Restart].includes(action)) {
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
      if (![Op.Bind, Op.Profile].includes(action))
        send({
          type: SocketEvent.Started,
          id: lastId,
          requestId: id,
          action: payload.action,
          names,
          profile,
        });
      refresh();
      while (openStatuses.includes(job.status)) {
        if (
          job.status === JobStatus.AwaitingApproval ||
          (queued && job.status === JobStatus.Pending)
        ) {
          if (action === Op.Bind || action === Op.Profile)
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
      if (job.status !== JobStatus.Succeeded)
        throw Error(job.error || actionName(job.status));
      if (action === Op.Bind || action === Op.Profile || action === Op.Switch) {
        const data = await request({ action: Op.Status });
        send({ type: SocketEvent.Status, data });
        if (action !== Op.Switch) return data;
      }
      return job.result || { output: job.output };
    };
    const unsubscribe = observe((data) => {
      if (!data) return;
      profile = data.profile;
      send({ type: SocketEvent.Status, data: { ...data, portalScope: scope } });
    });
    async function logs() {
      const job = watch;
      if (job) {
        try {
          const data = await api(root + "/query", job.body, {
            signal,
            passive: true,
          });
          if (watch === job) send({ type: SocketEvent.Logs, data, id: job.id });
        } catch (e) {
          if (watch === job)
            send({ type: SocketEvent.Logs, error: e.message, id: job.id });
        }
      }
      if (!signal.aborted)
        timer = setTimeout(logs, (me.intervals?.active || 2) * 1000);
    }
    queueMicrotask(() => send({ type: SocketEvent.Ready, activity: [] }));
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
