import {
  cacheLifetime,
  offlineCopy,
  portalKey,
  readSaved,
  save,
  syncOffline,
} from "#model/portal";

import { mergeHealth, readStates, retainPending } from "#api/statusCycle";

export function portalSnapshots({ me, prefsRef, read, signal, update }) {
  let entries = [];
  const known = new Map();
  const cacheKey = (e) => portalKey(me, ["offline", e.id, e.organization_user]);
  const cacheAllowed = (e) =>
    cacheLifetime(me, e) > 0 && prefsRef.current.offline;
  function stillFresh(e, record) {
    const lifetime = cacheLifetime(me, e);
    return lifetime > 0 && record?.updated > Date.now() / 1000 - lifetime;
  }
  const store = (e) => {
    const previous = known.get(e.id);
    if (
      previous &&
      previous.user === e.organization_user &&
      previous.ttl === cacheLifetime(me, e)
    )
      return previous;
    const record = {
      value: undefined,
      user: e.organization_user,
      ttl: cacheLifetime(me, e),
    };
    known.set(e.id, record);
    return record;
  };
  function syncIndex() {
    syncOffline(
      entries,
      prefsRef.current.offline,
      cacheKey,
      (e) => cacheLifetime(me, e),
      !me.team,
    );
  }
  function saveSnapshot(entry, { data, updated }) {
    if (cacheAllowed(entry))
      save(cacheKey(entry), {
        name: entry.name,
        updated,
        data: offlineCopy(data),
      });
  }
  function persist() {
    syncIndex();
    for (const entry of entries) {
      const snapshot = known.get(entry.id)?.value;
      if (snapshot?.data && stillFresh(entry, snapshot))
        saveSnapshot(entry, snapshot);
    }
  }
  async function load(entry) {
    const record = store(entry);
    if (record.running) return;
    record.running = true;
    try {
      const root = "/workspaces/" + encodeURIComponent(entry.id);
      const layout = !record.value;
      const publish = (data) => {
        if (signal.aborted || known.get(entry.id) !== record) return;
        if (!Array.isArray(data?.services)) throw Error();
        const updated = layout ? undefined : Math.floor(Date.now() / 1000);
        if (!layout) data = retainPending(record.value?.data, data);
        record.value = { data, updated };
        if (!layout) saveSnapshot(entry, record.value);
      };
      if (layout) publish(await read(root + "/layout"));
      else
        await readStates(
          (frame) => read(root, frame),
          publish,
          (incoming) => {
            if (
              signal.aborted ||
              known.get(entry.id) !== record ||
              record.value?.offline
            )
              return;
            const data = mergeHealth(record.value?.data, incoming);
            if (!data || data === record.value.data) return;
            record.value = { ...record.value, data };
            saveSnapshot(entry, record.value);
            const value = record.value;
            update((old) => ({ ...old, [entry.id]: value }));
          },
        );
    } catch (e) {
      if (signal.aborted || known.get(entry.id) !== record) return;
      if ([401, 403, 404].includes(e.status)) {
        save(cacheKey(entry), null);
        record.value = null;
      } else if (!record.value?.updated && cacheAllowed(entry)) {
        const cached = readSaved(cacheKey(entry), null);
        if (Array.isArray(cached?.data?.services)) record.value = cached;
      }
      if (!stillFresh(entry, record.value)) {
        record.value = null;
        save(cacheKey(entry), null);
      }
      record.value = { ...record.value, offline: true };
    } finally {
      record.running = false;
    }
    if (signal.aborted || known.get(entry.id) !== record) return;
    const value = record.value;
    update((old) => ({ ...old, [entry.id]: value }));
  }

  function reconcile(items) {
    entries = items;
    const visible = new Set(items.map((e) => e.id));
    for (const id of known.keys())
      if (!visible.has(id)) {
        known.delete(id);
      }

    syncIndex();
    update(Object.fromEntries(items.map((e) => [e.id, store(e).value])));
  }
  function disconnected() {
    update((old) =>
      Object.fromEntries(
        entries.map((e) => [
          e.id,
          {
            ...(stillFresh(e, old[e.id]) ? old[e.id] : null),
            offline: true,
          },
        ]),
      ),
    );
  }
  return { load, reconcile, disconnected, persist };
}
