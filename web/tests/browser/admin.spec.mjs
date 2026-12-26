import { randomUUID } from "node:crypto";
import { createServer } from "node:net";
import { expect, test as base } from "playwright/test";

import { openTab, withStack } from "./stack.mjs";

const config = (server = "enabled: false") => `
version: 1
name: Admin tests
server: {${server}}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  sample:
    name: Sample service
    control: {local: {read_only: false, run: 'exec sleep 120'}}
`;

const button = (page, name) => page.getByRole("button", { name, exact: true });
const mode = (page) => page.getByRole("switch", { name: "Server mode" });
const box = (page) => page.locator(".tokenBox code");
const reset = (page) => button(page, "Restore YAML setting");

async function open(context, address, onFrame) {
  const tab = await openTab(context, address, "", onFrame);
  await button(tab.page, "Admin").click();
  await expect(tab.page).toHaveURL(/\?view=admin$/);
  await expect(mode(tab.page)).toBeEnabled();
  return tab;
}

const test = base.extend({
  admin: async ({ context }, use) =>
    withStack(config(), [], async ({ address, ws }) => {
      await use({
        open: (onFrame) => open(context, address, onFrame),
        ws,
        status: () => JSON.parse(ws("server", "status", "--json")),
        url: new URL("/api/v1/snapshot", address),
      });
    }),
});

async function check(page, enabled, token, overridden = true) {
  await expect(mode(page)).toBeEnabled();
  await expect(mode(page)).toHaveAttribute("aria-checked", String(enabled));
  await expect(mode(page)).toHaveText(enabled ? "Enabled" : "Disabled");
  await expect(reset(page)).toHaveCount(Number(overridden));
  await expect(
    button(page, token ? "Replace token" : "Create token"),
  ).toBeEnabled();
  await expect(button(page, "Revoke")).toHaveCount(Number(token));
  await expect(page.locator(".apiPath + small")).toContainText(
    !enabled
      ? "Access blocked"
      : token
        ? "Bearer token access"
        : "Create a token to allow access",
  );
}

async function access(url, key, allowed) {
  const response = await fetch(url, {
    headers: key ? { Authorization: "Bearer " + key } : {},
  });
  expect(response.status).toBe(allowed ? 200 : 403);
  const text = await response.text();
  if (key) expect(text.includes(key)).toBe(false);
  if (allowed) expect(text).toContain("sample");
}

async function confirmAction(page, name, accept = true) {
  await button(page, name).click();
  const modal = page.getByRole("dialog", {
    name: /stop working for all clients/,
  });
  await button(modal, accept ? name : "Cancel").click();
}

async function issue(page, replace = false) {
  const previous = (await box(page).count())
    ? await box(page).textContent()
    : null;
  if (replace) await confirmAction(page, "Replace token");
  else await button(page, "Create token").click();
  await expect(mode(page)).toBeEnabled();
  await expect(box(page)).toBeVisible();
  const token = await box(page).textContent();
  expect(token.length).toBe(64);
  expect(token === previous).toBe(false);
  return token;
}

async function offline(tab) {
  await tab.interrupt();
  const { page } = tab;
  await expect(page.locator("main [role=alert]")).toBeVisible();
  await expect(box(page)).toHaveCount(0);
  await expect(page.locator("main button:enabled")).toHaveCount(0);
}

for (const action of [
  "enable",
  "disable",
  "reset",
  "generate",
  "replace",
  "revoke",
]) {
  for (const outage of [
    "live",
    "editor offline",
    "observer offline",
    "both offline",
  ]) {
    for (const [mask, label] of [
      "neither",
      "editor",
      "observer",
      "both",
    ].entries()) {
      test(`${action} - ${outage} - reload ${label}`, async ({ admin }) => {
        const tabs = await Promise.all([admin.open(), admin.open()]);
        const [editor, observer] = tabs;
        const { page } = editor;
        const each = (fn) => Promise.all(tabs.map(fn));
        const loads = [0, 0];
        tabs.forEach((tab, i) => tab.page.on("load", () => loads[i]++));
        const before = action !== "enable";
        const hadToken = action !== "generate";
        if (before) await mode(page).click();
        const old = hadToken ? await issue(page) : null;
        await each((tab) => check(tab.page, before, hadToken, before));
        await expect(box(observer.page)).toHaveCount(0);
        if (old) await access(admin.url, old, before);
        const blocked = (i) =>
          outage === "both offline" ||
          outage === (i === 0 ? "editor offline" : "observer offline");
        if (blocked(1)) await offline(observer);
        let key = old;
        if (action === "reset") await reset(page).click();
        else if (action === "revoke") await confirmAction(page, "Revoke");
        else if (action === "generate" || action === "replace")
          key = await issue(page, hadToken);
        else await mode(page).click();
        const enabled = !["reset", "disable"].includes(action);
        const token = action !== "revoke";
        const overridden = action !== "reset";
        await check(page, enabled, token, overridden);
        if (blocked(0)) await offline(editor);
        await each(async (tab, i) => {
          if (mask & (1 << i)) {
            if (blocked(i)) await tab.reload();
            else await tab.page.reload();
          }
        });
        await each(async (tab, i) => {
          if (blocked(i)) await tab.reconnect();
          await check(tab.page, enabled, token, overridden);
          await expect(tab.page.locator("main [role=alert]")).toHaveCount(0);
          const visible = i === 0 && token && !blocked(i) && !(mask & 1);
          await expect(box(tab.page)).toHaveCount(Number(visible));
          if (visible)
            expect((await box(tab.page).textContent()) === key).toBe(true);
        });
        expect(loads).toEqual([mask & 1, mask >> 1]);
        const status = admin.status();
        expect(status).toMatchObject({ enabled, has_token: token, overridden });
        expect("token" in status).toBe(false);
        await access(admin.url, key, enabled && token);
        if (old && old !== key) await access(admin.url, old, false);
      });
    }
  }
}

for (const action of ["Replace token", "Revoke"]) {
  for (const accept of [false, true]) {
    test(`${action} in a second tab - accept ${accept}`, async ({ admin }) => {
      const { page } = await admin.open();
      const { page: other } = await admin.open();
      await mode(page).click();
      const key = await issue(page);
      await check(other, true, true);
      await confirmAction(other, action, accept);
      const remains = !accept || action === "Replace token";
      await check(other, true, remains);
      await check(page, true, remains);
      await expect(box(page)).toHaveCount(Number(!accept));
      await access(admin.url, key, !accept);
      if (accept && remains) {
        await expect(box(other)).toBeVisible();
        await access(admin.url, await box(other).textContent(), true);
      } else await expect(box(other)).toHaveCount(0);
    });
  }
}

test("hide and navigation never restore a token or persist it in browser storage", async ({
  admin,
}) => {
  const { page } = await admin.open();
  const key = await issue(page);
  await button(page, "Hide").click();
  await expect(box(page)).toHaveCount(0);
  const next = await issue(page, true);
  await button(page, "Resources").click();
  await page.goBack();
  await check(page, false, true, false);
  await expect(box(page)).toHaveCount(0);
  const leaked = await page.evaluate(
    (keys) =>
      keys.some((key) =>
        [
          globalThis.localStorage,
          globalThis.sessionStorage,
          globalThis.history.state,
          globalThis.location.href,
        ].some((item) => JSON.stringify(item).includes(key)),
      ),
    [key, next],
  );
  expect(leaked).toBe(false);
});

for (const reload of [false, true]) {
  test(
    "lost generation reply is never replayed - reload " + reload,
    async ({ admin }) => {
      const tab = await admin.open();
      const { page } = tab;
      const { page: other } = await admin.open();
      await mode(page).click();
      const held = tab.holdNext((event) => Boolean(event.data?.token));
      await button(page, "Create token").click();
      await held;
      await check(other, true, true);
      await offline(tab);
      if (reload) await tab.reload();
      const replacement = await issue(other, true);
      await tab.reconnect();
      await check(page, true, true);
      await expect(box(page)).toHaveCount(0);
      await access(admin.url, replacement, true);
    },
  );
}

test("a delayed generation reply cannot reveal an already replaced token", async ({
  admin,
}) => {
  const tab = await admin.open();
  const { page } = tab;
  const { page: other } = await admin.open();
  await mode(page).click();
  const held = tab.holdNext((event) => Boolean(event.data?.token));
  await button(page, "Create token").click();
  const release = await held;
  await check(other, true, true);
  const key = await issue(other, true);
  release();
  await check(page, true, true);
  await expect(box(page)).toHaveCount(0);
  await access(admin.url, key, true);
});

test("late initial status cannot overwrite a newer notification", async ({
  admin,
}) => {
  const tab = await admin.open();
  const { page } = tab;
  const { page: other } = await admin.open();
  await button(page, "Resources").click();
  const held = tab.holdNext((event) => event.data?.has_token === false);
  await button(page, "Admin").click();
  const release = await held;
  await issue(other);
  await check(page, false, true, false);
  release();
  await mode(page).click();
  await check(page, true, true);
});

base(
  "enabled YAML, override and reset preserve the managed token",
  async ({ context }) => {
    await withStack(config("enabled: true"), null, async ({ address }) => {
      const { page } = await open(context, address);
      const { page: other } = await open(context, address);
      await check(page, true, false, false);
      const key = await issue(page);
      await mode(other).click();
      await check(page, false, true);
      await reset(page).click();
      await check(other, true, true, false);
      await access(new URL("/api/v1/snapshot", address), key, true);
    });
  },
);

base(
  "an external token cannot be replaced or revoked in the dashboard",
  async ({ context }) => {
    const peerKey = randomUUID();
    await withStack(
      config("enabled: true"),
      null,
      async ({ address }) => {
        const { page } = await open(context, address);
        const url = new URL("/api/v1/snapshot", address);
        await expect(page.getByText(/WS_PEER_KEY/)).toBeVisible();
        await expect(
          page.locator("main .controls button, .tokenBox"),
        ).toHaveCount(0);
        await access(url, peerKey, true);
        await mode(page).click();
        await expect(mode(page)).toHaveAttribute("aria-checked", "false");
        await access(url, peerKey, false);
        await reset(page).click();
        await expect(mode(page)).toHaveAttribute("aria-checked", "true");
        await access(url, peerKey, true);
      },
      { peerKey },
    );
  },
);

base(
  "occupied publication port reports failure and recovers after retry",
  async ({ context }) => {
    const listener = createServer();
    await new Promise((resolve) => listener.listen(0, "127.0.0.1", resolve));
    const { port } = listener.address();
    try {
      await withStack(
        config("enabled: false, host: 127.0.0.1, port: " + port),
        null,
        async ({ address }) => {
          const { page } = await open(context, address);
          const { page: other } = await open(context, address);
          const key = await issue(page);
          await mode(page).click();
          await expect(other.locator(".apiPath + small")).toContainText(
            "Startup failed",
          );
          await expect(page.locator("main [role=alert]")).toBeVisible();
          await mode(page).click();
          await check(other, false, true);
          await new Promise((resolve) => listener.close(resolve));
          await mode(page).click();
          await check(other, true, true);
          const url = "http://127.0.0.1:" + port + "/api/v1/snapshot";
          await expect(other.locator(".apiPath")).toContainText(url);
          await access(url, key, true);
          await mode(other).click();
          await check(page, false, true);
          await expect
            .poll(() =>
              fetch(url).then(
                () => false,
                () => true,
              ),
            )
            .toBe(true);
        },
      );
    } finally {
      if (listener.listening) listener.close();
    }
  },
);

test("other tabs receive invalidations without credentials or token digests", async ({
  admin,
}) => {
  const { page } = await admin.open();
  const frames = [];
  const { page: other } = await admin.open((event) => frames.push(event));
  await mode(page).click();
  const first = await issue(page);
  await check(other, true, true);
  const second = await issue(page, true);
  await confirmAction(page, "Revoke");
  await check(other, true, false);
  const changes = frames.filter((event) => event.type === "admin_changed");
  expect(changes.length).toBe(4);
  for (const event of changes)
    expect(Object.keys(event).sort()).toEqual(["token_revision", "type"]);
  const data = JSON.stringify(frames);
  expect(
    [first, second, '"digest"', '"token"'].some((value) =>
      data.includes(value),
    ),
  ).toBe(false);
});

for (const action of ["enable", "disable", "reset", "replace", "revoke"]) {
  test(
    "issuer loses the connection after " +
      action +
      " and receives a newer state",
    async ({ admin }) => {
      const tab = await admin.open();
      const { page } = tab;
      const { page: other } = await admin.open();
      if (action !== "enable") await mode(page).click();
      const original = await issue(page);
      await check(other, action !== "enable", true, action !== "enable");
      const pending = tab.holdNext(
        (event) =>
          event.type === "result" &&
          (action === "replace"
            ? Boolean(event.data?.token)
            : typeof event.data?.enabled === "boolean"),
      );
      if (action === "replace" || action === "revoke")
        await confirmAction(
          page,
          action === "replace" ? "Replace token" : "Revoke",
        );
      else if (action === "reset") await reset(page).click();
      else await mode(page).click();
      await pending;
      await offline(tab);
      const enabled = action !== "disable" && action !== "reset";
      await check(other, enabled, action !== "revoke", action !== "reset");
      const latest = await issue(other, action !== "revoke");
      await mode(other).click();
      await check(other, !enabled, true);
      await tab.reconnect();
      await check(page, !enabled, true);
      await expect(box(page)).toHaveCount(0);
      await access(admin.url, original, false);
      await access(admin.url, latest, !enabled);
    },
  );
}

for (const allowed of [true, false]) {
  test(
    "copy the one-time token - clipboard allowed " + allowed,
    async ({ admin }) => {
      const { page } = await admin.open();
      // Keep test credentials out of the host clipboard.
      await page.evaluate((ok) => {
        const { navigator, document } = globalThis;
        Object.defineProperty(navigator, "clipboard", {
          value: {
            writeText: async (value) => {
              if (
                !ok ||
                value !== document.querySelector(".tokenBox code").textContent
              )
                throw new Error("Clipboard unavailable");
            },
          },
        });
      }, allowed);
      await issue(page);
      await button(page, "Copy").click();
      if (allowed) await expect(button(page, "Copied")).toBeVisible();
      else
        await expect(page.locator("main [role=alert]")).toHaveText(
          "Copy the token manually",
        );
      await issue(page, true);
      await expect(button(page, "Copy")).toBeVisible();
      await expect(page.locator("main [role=alert]")).toHaveCount(0);
    },
  );
}

test("close all tabs and reopen without replaying the secret", async ({
  admin,
}) => {
  const { page } = await admin.open();
  await mode(page).click();
  const key = await issue(page);
  await page.close();
  const { page: other } = await admin.open();
  await check(other, true, true);
  await expect(box(other)).toHaveCount(0);
  await access(admin.url, key, true);
  await confirmAction(other, "Revoke");
  await other.close();
  const last = await admin.open();
  await check(last.page, true, false);
  await access(admin.url, key, false);
});

base("example Admin stays read-only after a reload", async ({ page }) => {
  await withStack(config(), null, async ({ ws }) => {
    const url = ws("--example", "ui", "start", "--port", "0")
      .trim()
      .split(/\s+/)
      .at(-1);
    try {
      await page.goto(url);
      await button(page, "Admin").click();
      for (const reload of [false, true]) {
        if (reload) await page.reload();
        await expect(
          page.getByText("Access management is disabled in the example."),
        ).toBeVisible();
        await expect(
          page.locator("main button, .tokenBox, .apiPath"),
        ).toHaveCount(0);
      }
    } finally {
      ws("--example", "ui", "stop");
    }
  });
});

for (const revoke of [false, true]) {
  base(
    "rotation while disabled survives dashboard restart - revoke " + revoke,
    async ({ context }) => {
      await withStack(config(), null, async ({ address, ws }) => {
        const { page } = await open(context, address);
        const original = await issue(page);
        const next = await issue(page, true);
        if (revoke) await confirmAction(page, "Revoke");
        await check(page, false, !revoke, false);
        await mode(page).click();
        await check(page, true, !revoke);
        await page.close();
        ws("ui", "stop");
        const url = ws("ui", "start", "--port", "0").trim().split(/\s+/).at(-1);
        const { page: reopened } = await open(context, url);
        await check(reopened, true, !revoke);
        await expect(box(reopened)).toHaveCount(0);
        const endpoint = new URL("/api/v1/snapshot", url);
        await access(endpoint, original, false);
        await access(endpoint, next, !revoke);
        await access(endpoint, null, false);
      });
    },
  );
}

async function resource(
  url,
  token,
  action,
  resource = "sample",
  extra = {},
  headers = {},
) {
  return fetch(new URL("/api/v1/resource", url), {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: "Bearer " + token,
      ...headers,
    },
    body: JSON.stringify({ resource, action, ...extra }),
  });
}

test("@golden named token rotation syncs permissions without broadcasting secrets", async ({
  admin,
}) => {
  const { page } = await admin.open();
  const other = await admin.open();
  await mode(page).click();
  await expect(mode(other.page)).toHaveAttribute("aria-checked", "true");
  await expect(page.getByLabel("Token name")).toHaveCount(0);
  await button(page, "New token").click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await expect(page.locator(".grantRows strong")).toHaveText("Sample service");
  await page.getByLabel("Token name").fill("reader");
  const lifetime = page.locator(".tokenFields .selectValue");
  await expect(lifetime).toHaveText("30 days");
  await page.locator(".tokenFields select").selectOption("604800");
  await expect(lifetime).toHaveText("7 days");
  await page.getByLabel("Logs - sample").check();
  await button(page, "Issue token").click();
  await expect(box(page)).toBeVisible();
  const token = await box(page).textContent();
  const reader = other.page
    .locator(".tokenList button")
    .filter({ hasText: "reader" });
  await expect(reader).toContainText("Expires");
  const expiry = admin.status().tokens.reader.expires_at;
  expect(expiry).toBeGreaterThan(Date.now() / 1000 + 604700);
  await expect(box(other.page)).toHaveCount(0);
  await reader.click();
  await expect(other.page.getByLabel("Logs - sample")).toBeChecked();
  expect((await resource(admin.url, token, "logs")).status).toBe(200);
  expect((await resource(admin.url, token, "restart")).status).toBe(403);
  await other.interrupt();
  await page.locator(".tokenEdit").filter({ hasText: "reader" }).click();
  await expect(page.getByLabel("Restart - sample")).toBeDisabled();
  await expect(page.getByLabel("Logs - sample")).toBeDisabled();
  await expect(
    page.locator(".grantButtons button,.tokenFields select,.tokenRevoke"),
  ).toHaveCount(0);
  const replacement = admin
    .ws("server", "token", "generate", "reader", "--grant", "sample=restart")
    .trim();
  expect(replacement !== token).toBe(true);
  await access(admin.url, token, false);
  await expect
    .poll(() => admin.status().tokens.reader.grants.sample)
    .toEqual(["restart"]);
  await other.reconnect();
  await expect(other.page.getByLabel("Restart - sample")).toBeChecked();
  expect((await resource(admin.url, token, "logs")).status).toBe(403);
  expect((await resource(admin.url, token, "restart")).status).toBe(403);
  expect((await resource(admin.url, replacement, "logs")).status).toBe(403);
  expect((await resource(admin.url, replacement, "restart")).status).toBe(200);
  expect(admin.status().tokens.reader.expires_at).toBeNull();
  await access(admin.url, replacement, true);
  await expect(box(other.page)).toHaveCount(0);
  admin.ws("server", "token", "revoke", "reader");
  await expect(reader).toHaveCount(0);
  await expect(box(page)).toHaveCount(0);
  await access(admin.url, replacement, false);
});

base(
  "API applies exact grants, rejects unrelated operations and isolates dependencies",
  async () => {
    const fixture =
      config(
        "enabled: true, tokens: {operator: {sample: [logs, start, stop, restart]}}",
      ).replace("exec sleep 120", "echo boot && exec sleep 120") +
      `
  child:
    dependencies: [sample]
    control: {local: {read_only: false, run: 'exec sleep 120'}}
  other:
    control: {local: {read_only: false, run: 'exec sleep 120'}}
`;
    await withStack(fixture, null, async ({ address, ws }) => {
      const url = new URL("/api/v1/snapshot", address);
      const operator = ws("server", "token", "generate", "operator").trim();
      const legacy = ws("server", "token", "generate").trim();
      const generated = ws(
        "server",
        "token",
        "generate",
        "two",
        "--grant",
        "child=start",
        "--grant",
        "other=logs",
      ).trim();
      const call = async (key, op, id = "sample", extra = {}, headers = {}) =>
        (await resource(url, key, op, id, extra, headers)).status;
      expect(await call(legacy, "start")).toBe(403);
      expect(await call(operator, "start", "other")).toBe(403);
      expect(await call(operator, "action")).toBe(403);
      expect(
        await call(
          operator,
          "logs",
          "sample",
          {},
          { Origin: "http://example.org" },
        ),
      ).toBe(403);
      expect(
        await call(operator, "start", "sample", { names: ["other"] }),
      ).toBe(422);
      expect(
        await call(operator, "start", "sample", { instance: "wrong" }),
      ).toBe(403);
      expect(await call(generated, "start", "child")).toBe(409);
      expect(
        JSON.parse(ws("status", "--json")).services.every(
          (s) => s.state === "stopped",
        ),
      ).toBe(true);
      expect(await call(operator, "start")).toBe(200);
      await expect
        .poll(
          async () =>
            (await (await resource(url, operator, "logs")).json()).output,
        )
        .toContain("boot");
      expect(await call(operator, "restart")).toBe(200);
      expect(await call(generated, "start", "child")).toBe(200);
      const blocked = await resource(url, operator, "stop");
      expect(blocked.status).toBe(409);
      expect((await blocked.json()).error).toMatchObject({
        code: "resource_in_use",
        params: { consumer: "child" },
      });
      ws("stop", "child");
      expect(await call(operator, "stop")).toBe(200);
      expect(await call(generated, "logs", "other")).toBe(200);
      const limited = ws(
        "server",
        "token",
        "generate",
        "two",
        "--grant",
        "child=logs",
      ).trim();
      await access(url, generated, false);
      expect(await call(limited, "logs", "other")).toBe(403);
      expect(await call(limited, "logs", "child")).toBe(200);
      expect(ws("server", "status", "--json").includes(limited)).toBe(false);
      const snapshot = ws(
        "server",
        "token",
        "generate",
        "two",
        "--status-only",
      ).trim();
      await access(url, limited, false);
      expect(await call(snapshot, "logs", "child")).toBe(403);
      await access(url, snapshot, true);
      ws("server", "token", "revoke", "operator");
      await access(url, operator, false);
      await access(url, snapshot, true);
      ws("server", "disable");
      expect(await call(snapshot, "logs", "child")).toBe(403);
    });
  },
);

base(
  "token expiration blocks status and resource access",
  async ({ context }) => {
    await withStack(config("enabled: true"), [], async ({ address, ws }) => {
      const url = new URL("/api/v1/snapshot", address);
      const { page } = await open(context, address);
      const token = ws(
        "server",
        "token",
        "generate",
        "temporary",
        "--grant",
        "sample=logs",
        "--ttl-seconds",
        "4",
      ).trim();
      const legacy = ws(
        "server",
        "token",
        "generate",
        "--ttl-seconds",
        "2",
      ).trim();
      await access(url, token, true);
      await access(url, legacy, true);
      const row = page.locator(".tokenEdit").filter({ hasText: "temporary" });
      await expect(row).toContainText("Active");
      await expect(box(page)).toHaveCount(0);
      await expect(row).toContainText("Expired", {
        timeout: 8000,
      });
      await access(url, token, false);
      await access(url, legacy, false);
      expect((await resource(url, token, "logs")).status).toBe(403);
      ws("server", "token", "revoke", "temporary");
      await expect(row).toHaveCount(0);
      expect(() =>
        ws("server", "token", "generate", "--ttl-seconds", "0"),
      ).toThrow();
    });
  },
);
