import { BrowserEvent } from "#model/localApp";
import { SocketEvent } from "#model/operations";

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
  try {
    resume = globalThis.sessionStorage?.getItem("ws.resumeJob");
  } catch {
    // The socket can still resume within the current page.
  }
  function open() {
    if (resume) url.searchParams.set("resume", resume);
    else url.searchParams.delete("resume");
    const connection = new WebSocket(url);
    socket = connection;
    socket.onopen = async () => {
      try {
        const key = typeof token === "function" ? await token() : token;
        if (connection.readyState === WebSocket.OPEN)
          connection.send(key || "");
      } catch {
        connection.close();
      }
    };
    socket.onmessage = ({ data }) => {
      const event = JSON.parse(data);
      const previous = resume;
      if (event.type === SocketEvent.Ready) {
        resume = event.active?.id;
        ready = true;
        delay = 500;
      }
      if (event.type === SocketEvent.Started) resume = event.id;
      if (event.type === SocketEvent.Finished) resume = undefined;
      // Reloads during an outage need the same cursor as a socket reconnect.
      if (resume !== previous) {
        try {
          if (resume)
            globalThis.sessionStorage?.setItem("ws.resumeJob", resume);
          else globalThis.sessionStorage?.removeItem("ws.resumeJob");
        } catch {
          // A full storage quota must not suppress the operation event.
        }
      }
      if (event.type !== SocketEvent.Result) return receive(event);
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
        ? "diagnostic.reopenLink"
        : "common.connectionLostReconnecting";
      for (const request of requests.values())
        request.reject(
          Object.assign(new Error(message), { reconnecting: !denied }),
        );
      requests.clear();
      if (closed) return;
      receive({ type: SocketEvent.Disconnected, error: message });
      if (denied) {
        window.dispatchEvent(new Event(BrowserEvent.LoginRequired));
      } else {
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
          return reject(new Error("common.noConnectionToWorkstation"));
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
