import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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

// A spawned shell may not have written its first PID yet. Only consume
// complete records, including when another process is appending a restart.
export function readPids(path) {
  let text;
  try {
    text = readFileSync(path, "utf8");
  } catch (error) {
    if (error.code === "ENOENT") return [];
    throw error;
  }
  const records = text.split("\n").slice(0, -1);
  for (const pid of records)
    if (!/^[1-9]\d*$/.test(pid)) throw new Error("Invalid PID in " + path);
  return records;
}

export async function waitForStart(path) {
  await expect.poll(() => readPids(path)).toHaveLength(1);
}

export async function withStack(
  config,
  resources,
  use,
  { peerKey = "", prepare, path } = {},
) {
  const cwd = mkdtempSync(join(tmpdir(), "ws-browser-"));
  const ws = (...args) =>
    execFileSync(process.env.WS_TEST_BIN, args, {
      cwd,
      env: {
        ...process.env,
        HOME: cwd,
        WS_PEER_KEY: peerKey,
        PATH: path ? path(cwd) : process.env.PATH,
      },
      encoding: "utf8",
      timeout: 15000,
    });
  try {
    writeFileSync(join(cwd, "workspace.yaml"), config);
    prepare?.(cwd);
    try {
      // An empty argument list starts the full stack. Null starts only the UI.
      if (resources !== null) ws("up", ...resources);
      const address = ws("ui", "start", "--port", "0")
        .trim()
        .split(/\s+/)
        .at(-1);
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
export async function openTab(context, address, profileId = "test", onFrame) {
  const page = await context.newPage();
  let blocked = false;
  let pending;
  let disconnect;
  let current;
  let synced = false;
  let loads = 0;
  // Firefox can finish the initial about:blank after newPage resolves.
  page.on("load", () => {
    if (page.url() !== "about:blank") loads++;
  });
  await page.routeWebSocket(/\/ws(?:\?.*)?$/, async (client) => {
    if (blocked) {
      await client.close();
      return;
    }
    current = client;
    synced = false;
    let ready = false;
    const server = client.connectToServer();
    server.onMessage((message) => {
      // Frames queued on the previous connection cannot confirm a reconnect.
      if (current !== client) return;
      const event = JSON.parse(message);
      onFrame?.(event);
      if (pending?.matches(event)) {
        pending.resolve(() => client.send(message));
        pending = null;
        return;
      }
      client.send(message);
      if (event.type === "ready") ready = true;
      if (event.type === "result" && Array.isArray(event.data?.services))
        synced = ready;
    });
    disconnect = () => Promise.all([client.close(), server.close()]);
  });
  await page.goto(address);
  const profile = page.locator(".profileSwitcher .profileTrigger");
  await expect(profile).toHaveJSProperty("value", profileId);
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
      current = undefined;
      synced = false;
      await disconnect();
      if (await page.locator(".environmentPage").count())
        await expect(page.locator(".scopeList [role=status]")).toHaveText(
          "Disconnected",
        );
      else if (await page.locator(".apiPath").count())
        await expect(
          page.getByRole("switch", { name: "Server mode" }),
        ).toBeDisabled();
      else await expect(profile).toBeDisabled();
    },
    async reload() {
      await page.reload();
      await expect(page.locator("main.loading")).toBeVisible();
    },
    async reconnect() {
      blocked = false;
      // A long outage can leave up to 8 seconds before the next attempt.
      // Wait for the handshake and the first workspace snapshot.
      await expect.poll(() => synced, { timeout: 15000 }).toBe(true);
    },
    async restore(reloads) {
      await this.reconnect();
      await expect(profile).toBeEnabled();
      expect(loads).toBe(1 + Number(reloads));
    },
  };
}

export async function chooseProfile(page, id) {
  await page.locator(".profileSwitcher .profileTrigger").click();
  await page
    .locator('.profileSwitcher [role=option][data-id="' + id + '"]')
    .click();
}

export async function chooseBindingScope(page, id) {
  await page.locator(".environmentChoices .pickerTrigger").click();
  await page
    .locator('.environmentChoices [role=option][data-id="' + id + '"]')
    .click();
}

const registry = Array.from(
  { length: 30 },
  (_, i) =>
    `    zone-${i}: {type: local, name: "Region ${i === 28 ? 29 : i}", read_only: false}`,
).join("\n");
export const manyEnvironments = `
version: 1
scopes:
  default: zone-0
  registry:
${registry}
default_profile: test
profiles:
  test:
    scope: zone-0
    overrides:
      services:
        api: {scope: zone-29}
        web: {scope: zone-27}
services:
  api: {control: {local: {read_only: false, run: 'exec sleep 90'}}}
  web: {control: {local: {read_only: false, run: 'exec sleep 90'}}}
`;
