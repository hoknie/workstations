// Requests are never replayed. The server reports any surviving operation on reconnect.
export function connect(token, receive) {
  const requests = new Map();
  const url = new URL("/ws", location.href);
  url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
  let socket,
    retry,
    resume,
    closed = false,
    ready = false,
    delay = 500;
  function open() {
    if (resume) url.searchParams.set("resume", resume);
    else url.searchParams.delete("resume");
    socket = new WebSocket(url);
    socket.onopen = () => socket.send(token || "");
    socket.onmessage = ({ data }) => {
      const event = JSON.parse(data);
      if (event.type === "ready") {
        resume = event.active?.id;
        ready = true;
        delay = 500;
      }
      if (event.type === "started") resume = event.id;
      if (event.type === "finished") resume = undefined;
      if (event.type !== "result") return receive(event);
      const request = requests.get(event.id);
      if (!request) return;
      requests.delete(event.id);
      if (event.error)
        request.reject(new Error(event.error.code, { cause: event.error }));
      else request.resolve(event.data);
    };
    socket.onclose = ({ code }) => {
      ready = false;
      const denied = code === 1008 || code === 4401;
      const message = denied
        ? "Reopen the link from the terminal"
        : "Connection lost. Reconnecting...";
      for (const request of requests.values())
        request.reject(
          Object.assign(new Error(message), { reconnecting: !denied }),
        );
      requests.clear();
      if (closed) return;
      receive({ type: "disconnected", error: message });
      if (!denied) {
        retry = setTimeout(open, delay);
        delay = Math.min(delay * 2, 8000);
      }
    };
  }
  open();
  return {
    request(payload, id = crypto.randomUUID()) {
      return new Promise((resolve, reject) => {
        if (!ready || socket.readyState !== WebSocket.OPEN)
          return reject(new Error("No connection to Workstation"));
        socket.send(JSON.stringify({ id, ...payload }));
        requests.set(id, { resolve, reject });
      });
    },
    close() {
      closed = true;
      clearTimeout(retry);
      socket.close();
    },
  };
}
