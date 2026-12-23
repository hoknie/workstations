import assert from "node:assert/strict";
import { test } from "node:test";

import { connect } from "#api/socket";

test("socket correlates concurrent requests, accepts pushes and never replays mutations", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const clients = [];
  class Socket {
    static OPEN = 1;
    readyState = 1;
    sent = [];
    constructor(url) {
      assert.equal(
        url.href,
        "ws://127.0.0.1:7310/ws" + (clients.length ? "?resume=running" : ""),
      );
      clients.push(this);
    }
    send(data) {
      this.sent.push(data);
    }
    push(event) {
      this.onmessage({ data: JSON.stringify(event) });
    }
    close() {
      this.onclose({ code: 1006 });
    }
  }
  const original = {
    WebSocket: globalThis.WebSocket,
    location: globalThis.location,
  };
  Object.assign(globalThis, {
    WebSocket: Socket,
    location: { href: "http://127.0.0.1:7310/#secret" },
  });
  const events = [];
  const client = connect("secret", (event) => events.push(event));
  try {
    const [ws] = clients;
    ws.onopen();
    assert.deepEqual(ws.sent, ["secret"]);
    await assert.rejects(client.request({ action: "up" }));
    ws.push({ type: "ready" });
    const failed = client.request({ action: "logs" }, "failed");
    const error = { code: "unknown_resource", params: { name: "worker" } };
    ws.push({ type: "result", id: "failed", error });
    await assert.rejects(failed, { cause: error });
    const startup = client.request({ action: "up" }, "a");
    const logs = client.request({ action: "logs" }, "b");
    ws.push({ type: "result", id: "b", data: { output: "first" } });
    assert.deepEqual(await logs, { output: "first" });
    ws.push({ type: "logs", id: "b", data: { output: "second" } });
    assert.equal(events.at(-1).data.output, "second");
    ws.push({ type: "started", id: "running", requestId: "a" });
    ws.close();
    await assert.rejects(startup, { reconnecting: true });
    assert.equal(events.at(-1).type, "disconnected");
    t.mock.timers.tick(499);
    assert.equal(clients.length, 1);
    t.mock.timers.tick(1);
    assert.equal(clients.length, 2);
    const next = clients[1];
    next.onopen();
    next.push({ type: "ready", active: { id: "running" } });
    assert.deepEqual(next.sent, ["secret"]);
    assert.equal(events.at(-1).active.id, "running");
  } finally {
    client.close();
    Object.assign(globalThis, original);
  }
});
