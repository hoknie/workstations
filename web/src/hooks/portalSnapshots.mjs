import {
  cacheLifetime,
  offlineCopy,
  portalKey,
  readSaved,
  save,
  syncOffline,
} from "#model/portal";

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
    let value;
    if (cacheAllowed(e)) {
      const cached = readSaved(cacheKey(e), null);
      if (stillFresh(e, cached) && Array.isArray(cached.data?.services))
        value = { ...cached, offline: true };
      else save(cacheKey(e), null);
    }
    const record = {
      value,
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
      const data = await read("/workspaces/" + encodeURIComponent(entry.id));
      if (!Array.isArray(data?.services)) throw Error();
      const updated = Math.floor(Date.now() / 1000);
      if (signal.aborted || known.get(entry.id) !== record) return;
      record.value = { data, updated };
      saveSnapshot(entry, record.value);
    } catch (e) {
      if (signal.aborted || known.get(entry.id) !== record) return;
      if ([401, 403, 404].includes(e.status)) {
        save(cacheKey(entry), null);
        record.value = null;
      }
      if (!stillFresh(entry, record.value)) {
        record.value = null;
        save(cacheKey(entry), null);
      }
      record.value = { ...record.value, offline: true };
    } finally {
      record.running = false;
    }
    update((old) => ({ ...old, [entry.id]: record.value }));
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
