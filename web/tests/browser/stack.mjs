import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test as base } from "playwright/test";

const filterWorkspace = (browserName) => `
version: 1
name: Filter tests ${browserName}
scopes:
  default: east
  registry:
    east: {type: local, name: East, read_only: false}
    west: {type: local, name: West, read_only: false}
default_profile: test
profiles:
  test:
    scope: east
    overrides:
      services:
        reader: {scope: west}
      infrastructure:
        inbox: {scope: west}
        archive: {scope: west}
services:
  writer: {tags: [jobs], control: {local: {read_only: false, run: 'sleep 600'}}}
  reader: {tags: [reports], control: {local: {run: 'sleep 600'}}}
  exporter: {tags: [jobs], control: {local: {run: 'sleep 600'}}}
infrastructure:
  inbox: {tags: [queues], control: {command: 'true'}}
  archive: {tags: [storage], control: {command: 'true'}}
`;

export async function withStack(config, resources, use) {
  const cwd = mkdtempSync(join(tmpdir(), "ws-browser-"));
  const ws = (...args) =>
    execFileSync(process.env.WS_TEST_BIN, args, {
      cwd,
      env: { ...process.env, HOME: cwd },
      encoding: "utf8",
      timeout: 15000,
    });
  try {
    writeFileSync(join(cwd, "workspace.yaml"), config);
    try {
      ws("up", ...resources);
      const address = ws("ui", "--port", "0").trim().split(/\s+/).at(-1);
      try {
        await use({ address, cwd, ws });
      } finally {
        await expect(async () => ws("ui", "stop")).toPass({ timeout: 8000 });
      }
    } finally {
      ws("down");
    }
  } finally {
    rmSync(cwd, { recursive: true, force: true });
  }
}

export const test = base.extend({
  dashboard: [
    async ({ browserName }, use) => {
      await withStack(filterWorkspace(browserName), ["writer"], ({ address }) =>
        use(address),
      );
    },
    { scope: "worker" },
  ],
});

// Only gate the WebSocket. Reloads still fetch the actual embedded dashboard.
export async function openTab(context, address, profileId = "test") {
  const page = await context.newPage();
  let blocked = false;
  let pending;
  let disconnect;
  let snapshots = 0;
  let connected = false;
  let loads = 0;
  page.on("load", () => loads++);
  await page.routeWebSocket(/\/ws(?:\?.*)?$/, async (client) => {
    if (blocked) {
      await client.close();
      return;
    }
    const server = client.connectToServer();
    server.onMessage((message) => {
      const event = JSON.parse(message);
      if (pending?.matches(event)) {
        pending.resolve(() => client.send(message));
        pending = null;
        return;
      }
      client.send(message);
      if (event.type === "ready") connected = true;
      if (event.type === "result" && Array.isArray(event.data?.services))
        snapshots++;
    });
    disconnect = () => Promise.all([client.close(), server.close()]);
  });
  await page.goto(address);
  const profile = page.locator("nav .profile select");
  await expect(profile).toHaveValue(profileId);
  return {
    page,
    // Delay one real reply while other frames continue to reach the page.
    holdNext(matches) {
      return new Promise((resolve) => {
        pending = { matches, resolve };
      });
    },
    async interrupt() {
      blocked = true;
      connected = false;
      await disconnect();
      await expect(profile).toBeDisabled();
    },
    async reload() {
      await page.reload();
      await expect(page.locator("main.loading")).toBeVisible();
    },
    async reconnect() {
      const before = snapshots;
      blocked = false;
      await expect.poll(() => snapshots).toBeGreaterThan(before);
      expect(connected).toBe(true);
    },
    async restore(reload) {
      await this.reconnect();
      await expect(profile).toBeEnabled();
      expect(loads).toBe(reload ? 2 : 1);
    },
  };
}
