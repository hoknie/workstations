// Release the status timer on the first frame. The rest of the stream only
// owns health results, never the workspace state or the next polling slot.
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
      accept(data);
      received = true;
      resolve(data);
    }
    read(frame).then(frame).catch(reject);
  });
}

export function mergeHealth(current, incoming) {
  if (!current || current.profile !== incoming.profile) return current;
  const completed = new Map(
    incoming.services
      .filter((row) => row.health_id && !row.health_pending)
      .map((row) => [row.health_id, row]),
  );
  let changed = false;
  const services = current.services.map((row) => {
    const result = row.health_pending && completed.get(row.health_id);
    if (!result || row.name !== result.name || row.state !== result.state)
      return row;
    changed = true;
    return { ...row, health: result.health, health_pending: false };
  });
  return changed ? { ...current, services } : current;
}
