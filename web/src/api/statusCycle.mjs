// The first host releases the timer. Later frames may only complete matching jobs.
export function readStates(read, accept, health) {
  return new Promise((resolve, reject) => {
    let received = false;
    function frame(data) {
      if (!Array.isArray(data?.services))
        throw Error("Invalid workspace snapshot");
      if (received) {
        health(data);
        return;
      }
      const accepted = accept(data);
      received = true;
      resolve(accepted ?? data);
    }
    read(frame).then(frame).catch(reject);
  });
}

export function retainPending(current, data) {
  if (!current || current.profile !== data.profile) return data;
  const previous = new Map(current.services.map((row) => [row.name, row]));
  const services = data.services.map((row) => {
    const old = previous.get(row.name);
    if (
      !row.host_pending ||
      !old ||
      old.scope !== row.scope ||
      old.control !== row.control
    )
      return row;
    return {
      ...row,
      state: old.state,
      health: old.health,
      health_id: old.health_id,
      health_pending: old.health_pending,
    };
  });
  return { ...data, services };
}

export function mergeHealth(current, incoming) {
  if (!current || current.profile !== incoming.profile) return current;
  const byName = new Map(incoming.services.map((row) => [row.name, row]));
  let changed = false;
  const sameCycle = current.services.every((row) => {
    const result = byName.get(row.name);
    return (
      result &&
      (row.host_pending || row.host_id) ===
        (result.host_pending || result.host_id)
    );
  });
  const services = current.services.map((row) => {
    const result = byName.get(row.name);
    if (!result) return row;
    if (row.host_pending && result.host_id === row.host_pending) {
      changed = true;
      return result;
    }
    if (sameCycle && result.pending_dependencies) {
      row = { ...row, pending_dependencies: result.pending_dependencies };
    }
    if (
      !row.health_pending ||
      !row.health_id ||
      row.health_id !== result.health_id ||
      result.health_pending ||
      row.state !== result.state
    )
      return row;
    changed = true;
    return { ...row, health: result.health, health_pending: false };
  });
  return changed ? { ...current, services } : current;
}
