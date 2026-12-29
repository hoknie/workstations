import { t } from "#i18n";

import { View } from "#model/appearance";
import { JobStage, JobStatus, Op, SocketEvent } from "#model/operations";
import {
  actionName,
  openStatuses,
  pathFor,
  portalKey,
  routeParts,
} from "#model/portal";
import { PortalPage, Risk } from "#model/portalTypes";

import { portalLogs } from "./portalLogs.mjs";
import { mergeHealth, readStates, retainPending } from "./statusCycle.mjs";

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
  reportFailure,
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
    let profile, lastId, latest;
    const send = (event) => {
      if (!signal.aborted && current()) receive(event);
    };
    const logs = portalLogs({
      api,
      workspace: entry.id,
      interval: (me.intervals?.active || 2) * 1000,
      send,
    });
    // Share a single snapshot across the batch and concurrent row commands.
    let poll;
    async function nextOperation(id) {
      if (!poll) {
        poll = new Promise((resolve) => setTimeout(resolve, 1000)).then(() => {
          poll = null;
          return api("/operations", undefined, { signal, passive: true });
        });
      }
      const job = (await poll).find((o) => o.id === id);
      if (!job) throw Error(t("state.unknown"));
      return job;
    }
    const request = async (payload, id = crypto.randomUUID()) => {
      if (signal.aborted || !current()) throw Error(t("state.cancelled"));
      let { action, names = [], ...fields } = payload;
      if (
        action === Op.Status &&
        (fields.profile == null ||
          profile === undefined ||
          fields.profile === profile)
      ) {
        const data = await readStates(
          (onSnapshot) =>
            api(root, undefined, { signal, passive: true, onSnapshot }),
          (snapshot) => {
            latest = retainPending(latest, snapshot);
            profile = snapshot.profile;
            return latest;
          },
          (update) => {
            const merged = mergeHealth(latest, update);
            if (merged !== latest) showSnapshot(merged);
          },
        );
        return { ...data, portalScope: scope };
      }
      if (action === Op.Unwatch || action === Op.Logs)
        return logs.request(payload, id);
      if (action === Op.Cancel)
        return api(
          "/operations/" +
            encodeURIComponent(lastId || fields.operation) +
            "/cancel",
          {},
          { signal },
        );
      const resource = names.length === 1 ? names[0] : undefined;
      if ([Op.Runtime, Op.Variables, Op.Placement].includes(action)) {
        const body = { ...fields, action, resource, names };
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
        (names.length > 1 &&
          ![Op.Start, Op.Stop, Op.Restart].includes(action)) ||
        (!names.length && [Op.Restart, Op.Stop].includes(action));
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
        expected_profile: fields.batch_id ? fields.profile : profile,
        request_id: id,
        confirm,
      };
      if (fields.batch_id) {
        const accepted = await api(root + "/operations", body, { signal });
        refresh();
        return accepted;
      }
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
      // Portal polls return snapshots. Forward only changes to the dashboard's event stream.
      const stages = new Map();
      while (openStatuses.includes(job.status)) {
        if ([Op.Start, Op.Restart, Op.Stop].includes(action) && job.progress) {
          for (const resource of names) {
            const stage = job.progress[resource];
            if (
              stage === stages.get(resource) ||
              !Object.values(JobStage).includes(stage) ||
              stage === JobStage.Log
            )
              continue;
            stages.set(resource, stage);
            send({ type: SocketEvent.Progress, id: job.id, resource, stage });
          }
        }
        if (
          job.status === JobStatus.AwaitingApproval ||
          (queued && job.status === JobStatus.Pending)
        ) {
          if (action === Op.Bind || action === Op.Profile)
            throw Error(actionName(job.status));
          return { output: actionName(job.status) };
        }
        job = await nextOperation(job.id);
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
    function showSnapshot(data) {
      if (!data) return;
      latest = data;
      profile = data.profile;
      send({ type: SocketEvent.Status, data: { ...data, portalScope: scope } });
    }
    const unsubscribe = observe(showSnapshot);
    queueMicrotask(() => send({ type: SocketEvent.Ready, activity: [] }));
    return {
      request,
      async waitForOperation(job) {
        while (
          openStatuses.includes(job.status) &&
          job.status !== JobStatus.AwaitingApproval
        )
          job = await nextOperation(job.id);
        refresh();
      },
      close() {
        controller.abort();
        logs.close();
        unsubscribe();
      },
    };
  }
  return {
    scope,
    reportFailure,
    current,
    connect,
    readRoute,
    visit,
  };
}
