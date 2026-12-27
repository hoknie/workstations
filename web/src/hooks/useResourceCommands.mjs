import { useRef, useState } from "react";

import { labels } from "#model/status";

// Follow-up commands have their own lifetime and never replace the batch job.
export function useResourceCommands(portal, socket, profile, refresh, batchId) {
  const requests = useRef(new Map());
  const [actions, setActions] = useState(new Map());

  const [completed, setCompleted] = useState(new Map());
  async function submit(service, action, { noDeps }) {
    const name = service.name;
    const client = socket.current;
    if (!portal?.current() || requests.current.has(name)) return;
    const id = crypto.randomUUID();
    requests.current.set(name, action);
    setActions(new Map(requests.current));
    let accepted;
    try {
      accepted = await client.request(
        {
          action,
          names: [name],
          profile,
          batch_id: batchId,
          no_deps: noDeps || undefined,
        },
        id,
      );
      await client.waitForOperation(accepted);
    } catch (e) {
      if (!accepted && portal.current() && socket.current === client)
        portal.reportFailure?.({
          id,
          title: { key: labels[action], target: service.title || name },
          targets: [{ id: name, name: service.title || name }],
          profile,
          error: e.cause ?? e.message,
        });
    } finally {
      if (accepted && portal.current() && socket.current === client) {
        await refresh();
        setCompleted((previous) => new Map(previous).set(name, batchId));
      }
      requests.current.delete(name);
      setActions(new Map(requests.current));
    }
  }
  return { actions, submit, completed };
}
