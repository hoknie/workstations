import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "playwright/test";

import { expectCentered } from "./drawer.mjs";

async function portalFixture(
  page,
  run,
  { docs = false, slowService = false } = {},
) {
  const home = mkdtempSync("/tmp/ws-p-");
  const env = {
    ...process.env,
    HOME: home,
    XDG_CONFIG_HOME: join(home, ".config"),
    WS_PEER_KEY: "",
  };
  const bin = process.env.WS_TEST_BIN;
  let child;
  try {
    if (docs) {
      const cfg = join(env.XDG_CONFIG_HOME, "workstation");
      mkdirSync(cfg, { recursive: true });
      writeFileSync(
        join(cfg, "portal.yaml"),
        "version: 1\napi_docs: true\nworkspaces: []\n",
      );
    }
    for (const name of ["Alpha", "Beta"]) {
      const dir = join(home, name);
      mkdirSync(dir);
      const file = join(dir, "workspace.yaml");
      writeFileSync(
        file,
        "version: 1\nname: Shared\nscopes:\n  default: test\n  registry:\n    test: {type: local, name: Local, read_only: false}\nservices:\n  api: {name: " +
          name +
          " service, tags: [shared], control: {local: {read_only: false, run: 'exec sleep 60'}}}\n" +
          (slowService && name === "Alpha"
            ? "  web: {name: Slow, control: {local: {read_only: false, run: 'exec sleep 60', hooks: {before_start: [{command: 'sleep 20'}]}}}}\n"
            : ""),
      );
      execFileSync(
        bin,
        ["portal", "catalog", "workspace", "add", file, "--name", name],
        {
          cwd: home,
          env,
          timeout: 10000,
        },
      );
    }
    child = spawn(
      bin,
      ["portal", "process", "start", "--foreground", "--port", "0"],
      {
        cwd: home,
        env,
      },
    );
    let output = "";
    for (const stream of [child.stdout, child.stderr])
      stream.on("data", (b) => (output += b));
    const link = () =>
      output.match(/http:\/\/127\.0\.0\.1:\d+\/#token=[\w.-]+/)?.[0];
    await expect.poll(() => Boolean(link()), { timeout: 10000 }).toBe(true);
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(link());
    const nav = page.getByRole("navigation", { name: "Portal navigation" });
    await expect(nav).toBeVisible();
    await expect(page.locator(".pt-card")).toHaveCount(2);
    expect(new URL(page.url()).hash).toBe("");
    const choose = (name) =>
      nav.getByRole("button", { name, exact: true }).click();
    const pairBrowser = () =>
      execFileSync(bin, ["portal", "browser", "pair"], {
        cwd: home,
        env,
        encoding: "utf8",
        timeout: 10000,
      }).trim();
    await run(choose, pairBrowser, home);
    expect(errors).toEqual([]);
  } finally {
    if (child && child.exitCode === null && child.signalCode === null) {
      const exit = once(child, "exit");
      child.kill();
      await exit;
    }
    const file = join(home, "Alpha", "workspace.yaml");
    try {
      execFileSync(bin, ["-c", file, "down"], {
        cwd: home,
        env,
        timeout: 10000,
      });
    } finally {
      rmSync(home, { recursive: true, force: true });
    }
  }
}

test("Portal serves the issues page on direct navigation", async ({ page }) =>
  portalFixture(page, async () => {
    await page.goto(new URL("/issues", page.url()).href);
    await expect(
      page.getByRole("heading", { name: "Attention needed" }),
    ).toBeVisible();
    await expect(page.getByText("No issues detected")).toBeVisible();
  }));

test("Portal isolates matching workspace names, filters, deep links and expired sessions", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    await choose("Workspaces");
    const alpha = page.locator(".pt-card").filter({ hasText: "Alpha" });
    await expect(alpha.getByText("Online", { exact: true })).toBeVisible();
    await alpha.getByRole("button", { name: "Favorite", exact: true }).click();
    await expect(
      alpha.getByRole("button", { name: "Favorite", exact: true }),
    ).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator("#portal-nav")).not.toContainText("Alpha");
    await choose("Favorites");
    await expect(page.locator(".pt-card")).toHaveCount(1);
    await expect(alpha).toBeVisible();
    await choose("Workspaces");
    await page
      .locator(".pt-card")
      .filter({ hasText: "Beta" })
      .getByRole("button", { name: "Favorite", exact: true })
      .click();
    await alpha.locator(".pt-open").click();
    await expect(page.locator(".pt-workspace")).toContainText("Alpha service");
    const box = page.getByRole("searchbox");
    await box.fill("api");
    const path = new URL(page.url()).pathname.split("/")[2];
    let resume, seen;
    const waiting = new Promise((resolve) => (seen = resolve));
    const paused = new Promise((resolve) => (resume = resolve));
    await page.route(
      "**/api/portal/workspaces/" + path,
      async (route) => {
        const response = await route.fetch();
        seen();
        await paused;
        await route.fulfill({ response });
      },
      { times: 1 },
    );
    await page
      .locator(".pt-top")
      .getByRole("button", { name: "Refresh" })
      .click();
    await waiting;
    await page.keyboard.press("Control+k");
    await page
      .getByRole("dialog")
      .getByRole("button", { name: /^Beta/ })
      .click();
    resume();
    await expect(page.locator(".pt-workspace")).toContainText("Beta service");
    await expect(box).toHaveValue("");
    await page.goBack();
    await expect(page.locator(".pt-workspace")).toContainText("Alpha service");
    await expect(box).toHaveValue("api");
    await page.keyboard.press("Control+k");
    const palette = page.getByRole("dialog");
    await palette.getByRole("searchbox").fill("Beta service");
    await palette.getByRole("button", { name: /Beta service/ }).click();
    await expect(page).toHaveURL(/\/w\/[^/]+\/resources\/api/);
    await page.reload();
    await expect(page.locator(".pt-workspace")).toContainText("Beta service");
    await page.route("**/api/portal/workspaces", (route) =>
      route.fulfill({ status: 401, json: { error: "Session expired" } }),
    );
    await page
      .locator(".pt-top")
      .getByRole("button", { name: "Refresh" })
      .click();
    await expect(
      page.getByRole("heading", { name: "Personal Portal" }),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Continue with single sign-on" }),
    ).toHaveCount(0);
    await expect(
      page.getByText("ws portal browser pair", { exact: true }),
    ).toBeVisible();
    expect(
      await page.evaluate(() => sessionStorage.getItem("portal.token")),
    ).toBeNull();
  }));

test("Portal shows notifications in groups of ten, unread by default", async ({
  page,
}) =>
  portalFixture(page, async () => {
    const json = Array.from({ length: 22 }, (_, index) => ({
      id: String(index),
      title: "Notice " + index,
      message: "Update",
      read: index === 0,
      created: 1700000000 - index,
    }));
    const requests = [];
    let read = false;
    await page.route("**/api/portal/notifications/read-all", (route) => {
      read = true;
      return route.fulfill({ json: { updated: 21 } });
    });
    await page.route("**/api/portal/notifications/page/*/*", (route) => {
      const [filter, start] = new URL(route.request().url()).pathname
        .split("/")
        .slice(-2);
      requests.push([filter, Number(start)]);
      const rows = json.filter((n) =>
        filter === "unread"
          ? !read && !n.read
          : filter === "errors"
            ? n.id === "18"
            : true,
      );
      return route.fulfill({
        json: {
          items: rows.slice(Number(start), Number(start) + 10),
          total: rows.length,
          revision: read ? "second" : "first",
          unread: read ? {} : { a: 21 },
        },
      });
    });
    await page.reload();
    const bell = page.locator(".pt-bell");
    await bell.click();
    const cards = page.locator(".pt-notice");
    const more = page.getByRole("button", { name: "Show more", exact: true });
    await expect(cards).toHaveCount(10);
    await expect(cards.first()).toContainText("Notice 1");
    expect(requests.every(([, offset]) => offset === 0)).toBe(true);
    await expect(bell.locator(".pt-unread")).toHaveText("21");
    await expect(
      page.getByRole("button", { name: "Mark all as read" }),
    ).toBeEnabled();
    await more.click();
    await expect(cards).toHaveCount(20);
    await more.click();
    await expect(cards).toHaveCount(21);
    await expect(cards.last()).toContainText("Notice 21");
    await expect(more).toHaveCount(0);
    expect(requests).toContainEqual(["unread", 10]);
    expect(requests).toContainEqual(["unread", 20]);
    await page.setViewportSize({ width: 390, height: 844 });
    const drawer = page.getByRole("dialog");
    await expect(
      drawer.getByRole("button", { name: "Unread", exact: true }),
    ).toHaveAttribute("aria-pressed", "true");
    await drawer.getByRole("button", { name: "Errors", exact: true }).click();
    await expect(cards).toHaveCount(1);
    await expect(cards).toContainText("Notice 18");
    await drawer.getByRole("button", { name: "All", exact: true }).click();
    await more.click();
    await expect(cards).toHaveCount(20);
    await drawer.getByRole("button", { name: "Mark all as read" }).click();
    await expect(bell.locator(".pt-unread")).toHaveCount(0);
    await expect(cards).toHaveCount(20);
    await page.keyboard.press("Escape");
    await bell.click();
    await expect(cards).toHaveCount(0);
    await expect(
      drawer.getByRole("button", { name: "Unread", exact: true }),
    ).toHaveAttribute("aria-pressed", "true");
    await drawer.getByRole("button", { name: "All", exact: true }).click();
    await expect(cards).toHaveCount(10);
  }));

test("Portal aligns settings and summarizes configuration revisions", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    await choose("Administration");
    await page.setViewportSize({ width: 652, height: 854 });
    const field = page.getByRole("spinbutton", {
      name: "Parallel operations per batch (1–32)",
    });
    await expect(field).toBeVisible();
    const positions = await page
      .locator(".configurationFields input")
      .evaluateAll((inputs) =>
        inputs.slice(0, 3).map((input) => input.getBoundingClientRect().top),
      );
    expect(positions).toEqual([positions[0], positions[0], positions[0]]);
    await field.fill("2");
    await field.blur();
    await page.getByRole("button", { name: "Validate", exact: true }).click();
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(page.getByText("Saved", { exact: true })).toBeVisible();
    await page.locator(".sectionRailPicker select").selectOption("audit");
    const change = page
      .locator("details.uiDisclosure")
      .filter({ hasText: /[a-f0-9]{9} → [a-f0-9]{9}/ });
    const summary = change.locator("summary");
    await expect(summary).toContainText("Edit configuration");
    await expect(summary).toContainText("Local · Workstation Portal");
    await summary.click();
    await expect(change.locator("code")).toHaveText(
      /config\.write · [a-f0-9]{64} -> [a-f0-9]{64}/,
    );
  }));

test("Portal applies the saved parallel operations limit to the next batch", async ({
  page,
}) =>
  portalFixture(page, async (choose, _, home) => {
    await choose("Administration");
    const field = page.getByRole("spinbutton", {
      name: "Parallel operations per batch (1–32)",
    });
    await expect(field).toHaveAttribute("placeholder", "8");
    await field.fill("1");
    await field.blur();
    await expect(
      page.getByRole("textbox", { name: "Configuration" }),
    ).toHaveValue(/max_parallel_operations: 1/);
    const button = (name) => page.getByRole("button", { name, exact: true });
    await button("Validate").click();
    await button("Save").click();
    await expect(page.getByText("Saved", { exact: true })).toBeVisible();
    await page.reload();
    await expect(field).toHaveValue("1");
    // Concurrent hooks would contend for the same directory and fail.
    writeFileSync(
      join(home, "Alpha", "workspace.yaml"),
      "version: 1\nname: Shared\nscopes: {default: test, registry: {test: {type: local, name: Local, read_only: false}}}\nservices:\n" +
        ["api", "worker", "web"]
          .map(
            (name) => `  ${name}:
    name: ${name === "api" ? "Backend" : name}
    ${name === "web" ? "dependencies: [api]" : ""}
    control:
      local:
        read_only: false
        run: 'exec sleep 60'
        hooks:
          before_start: [{command: 'mkdir exclusive && sleep ${name === "api" ? 5 : 0.5} && rmdir exclusive'}]
          before_stop: [{command: 'sleep ${name === "web" ? 4 : 0}'}]
`,
          )
          .join(""),
    );
    await choose("Workspaces");
    await page.locator(".pt-open").filter({ hasText: "Alpha" }).click();
    await page.setViewportSize({ width: 390, height: 844 });
    await button("Start stack (3)").click();
    const reason = (name) =>
      page.locator(`[data-resource="${name}"] > .waitReason`);
    await expect(reason("web")).toContainText(
      "Waiting for dependencies · Backend",
    );
    await expect(reason("worker")).toContainText(
      "Waiting for a slot · 1/1 in use",
    );
    await expect(reason("api")).toHaveCount(0);
    await expect(page.locator("dialog")).toHaveCount(0);
    await page.locator(".pt-bell").click();
    const lines = page.locator(".operationNotice .noticeDetails .noticeLine");
    await expect(lines.filter({ hasText: "web" })).toContainText(
      "Waiting for dependencies · Backend",
    );
    await expect(lines.filter({ hasText: "worker" })).toContainText(
      "Waiting for a slot · 1/1 in use",
    );
    await expect(page.locator(".noticeDetails .waitReason")).toHaveCount(0, {
      timeout: 12000,
    });
    await page.keyboard.press("Escape");
    await expect(button("Stop stack (3)")).toBeEnabled({ timeout: 10000 });
    await page.setViewportSize({ width: 1440, height: 900 });
    await expect(page.locator(".row > .waitReason")).toHaveCount(0);
    await button("Stop stack (3)").click();
    await expect(reason("api")).toContainText(
      "Waiting for services to stop · web",
    );
    await page.locator(".pt-bell").click();
    await expect(
      lines
        .filter({ hasText: "Backend" })
        .filter({ hasText: "Waiting for services to stop · web" }),
    ).toHaveCount(1);
    await page.keyboard.press("Escape");
    await expect(button("Start stack (3)")).toBeEnabled({ timeout: 10000 });
  }));

test("Portal runs another command before the local batch finishes", async ({
  page,
}) =>
  portalFixture(
    page,
    async () => {
      await page.locator(".pt-open").filter({ hasText: "Alpha" }).click();
      const button = (name) => page.getByRole("button", { name, exact: true });
      await button("Start stack (2)").click();
      const slow = button("Start Slow").locator(".uiSpinner");
      await expect(slow).toBeVisible();
      await button("Stop Alpha service").click();
      await expect(button("Start Alpha service")).toBeEnabled({
        timeout: 8000,
      });
      await expect(slow).toBeVisible();
      await button("Start Alpha service").click();
      await expect(button("Stop Alpha service")).toBeEnabled({ timeout: 8000 });
      await expect(slow).toBeVisible();
      await page.locator(".pt-bell").click();
      await page
        .locator(".operationNotice")
        .filter({ hasText: "1 / 2" })
        .getByRole("button", { name: "Cancel", exact: true })
        .click();
      await expect(
        page.locator(".operationNotice").filter({ hasText: "Cancelled" }),
      ).toHaveCount(1);
      await page.keyboard.press("Escape");
      await expect(slow).toHaveCount(0);
      await page.reload();
      await expect(button("Stop Alpha service")).toBeEnabled();
      await expect(button("Start Slow")).toBeEnabled();
    },
    { slowService: true },
  ));

test("Portal starts and stops an isolated process, validates configuration and renders mobile navigation", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    await page.locator(".pt-open").filter({ hasText: "Alpha" }).click();
    await page.setViewportSize({ width: 1512, height: 854 });
    const start = page.getByRole("button", { name: "Start Alpha service" });
    const stop = page.getByRole("button", { name: "Stop Alpha service" });
    const close = () =>
      page
        .getByRole("dialog")
        .getByRole("button", { name: "Close", exact: true })
        .click();
    await expect(start).toBeEnabled();
    await page.locator("button.target").first().click();
    await expectCentered(page);
    await close();
    const restart = page.getByRole("button", { name: "Restart Alpha service" });
    for (const [button, next] of [
      [start, stop],
      [restart, stop],
      [stop, start],
    ]) {
      await button.click();
      await expect(page.locator("dialog, .liveBar")).toHaveCount(0);
      await expect(next).toBeEnabled({ timeout: 10000 });
      await expect(page.locator("dialog, .liveBar")).toHaveCount(0);
    }
    const bell = page.locator(".pt-bell");
    await bell.click();
    const mark = page.getByRole("button", { name: "Mark all as read" });
    const notices = page.locator(".pt-notice").filter({ hasText: "Succeeded" });
    await expect(notices).toHaveCount(3);
    await expectCentered(page);
    for (const action of ["Start", "Restart", "Stop"]) {
      const notice = notices.filter({ hasText: "Alpha · " + action });
      await expect(notice).toContainText("1 / 1");
    }
    await mark.click();
    await expect(page.locator(".pt-notice i")).toHaveCount(0);
    await expect(notices).toHaveCount(0);
    await close();
    await page.reload();
    await bell.click();
    await expect(mark).toBeDisabled();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "All", exact: true })
      .click();
    await expect(notices).toHaveCount(3);
    await expect(bell.locator(".pt-unread")).toHaveCount(0);
    const clear = page.getByRole("button", {
      name: "Clear history",
      exact: true,
    });
    await clear.click();
    await page.keyboard.press("Escape");
    await expect(notices).toHaveCount(3);
    await clear.click();
    await page
      .getByRole("dialog", { name: "Clear history" })
      .getByRole("button", { name: "Clear", exact: true })
      .click();
    await expect(
      page.getByText("No notifications", { exact: true }),
    ).toBeVisible();
    await close();
    await choose("Activity");
    const started = page
      .locator(".pt-row")
      .getByText("Start Alpha service", { exact: true });
    await started.click();
    await expectCentered(page);
    await close();
    await expect(started).toHaveCount(1);
    await expect(
      page.locator(".pt-row").filter({ hasText: "Succeeded" }),
    ).toHaveCount(3);
    await choose("Administration");
    await expect(
      page.getByRole("textbox", { name: "Configuration" }),
    ).toBeVisible();
    await page.getByRole("button", { name: "Validate", exact: true }).click();
    await expect(page.getByText("Configuration is valid.")).toBeVisible();
    await choose("Workspaces");
    await page.setViewportSize({ width: 390, height: 844 });
    expect(
      await page.evaluate(
        () => globalThis.document.body.scrollWidth <= globalThis.innerWidth,
      ),
    ).toBe(true);
    await page.getByRole("button", { name: "Toggle sidebar" }).click();
    await choose("Overview");
    await expect(page.getByRole("heading", { name: "Overview" })).toBeVisible();
  }));

test("Portal preserves the offline timestamp, filters alerts and reconnects without replay", async ({
  page,
  context,
  browserName,
}) => {
  // Headless WebKit denies permission even when Playwright grants it.
  const denied = browserName === "webkit";
  if (!denied) await context.grantPermissions(["notifications"]);
  await portalFixture(page, async (choose) => {
    await choose("Settings");
    const settings = (name) =>
      page
        .locator(".pt-options")
        .getByRole("button", { name, exact: true })
        .click();
    await settings("Notifications");
    await settings("Enable browser notifications");
    const notification = denied
      ? "Enable browser notifications"
      : "Disable browser notifications";
    await expect(
      page.getByRole("button", { name: notification }),
    ).toBeEnabled();
    const mute = page
      .locator(".pt-options")
      .getByRole("checkbox", { name: /Alpha/ });
    await mute.uncheck();
    await expect(mute).not.toBeChecked();
    await settings("Preferences");
    await page.getByLabel("Keep last known status for offline viewing").check();
    await choose("Workspaces");
    const card = (name) => page.locator(".pt-card").filter({ hasText: name });
    const alpha = card("Alpha");
    const refresh = () =>
      page.locator(".pt-top").getByRole("button", { name: "Refresh" }).click();
    await expect(alpha.getByText("Online", { exact: true })).toBeVisible();
    const catalog = await page.evaluate(async () => {
      const response = await fetch("/api/portal/workspaces", {
        headers: {
          Authorization: "Bearer " + sessionStorage.getItem("portal.token"),
        },
      });
      return response.json();
    });
    const path =
      "**/api/portal/workspaces/" + catalog.find((e) => e.name === "Alpha").id;
    let writes = 0;
    page.on("request", (request) => {
      if (request.method() === "POST" && request.url().endsWith("/operations"))
        writes++;
    });
    await refresh();
    await expect
      .poll(() =>
        page.evaluate(() =>
          Object.keys(localStorage).some((k) => k.includes("offline")),
        ),
      )
      .toBe(true);
    await page.route(path, (route) =>
      route.fulfill({ status: 503, json: { error: "Offline" } }),
    );
    await refresh();
    await expect(alpha.getByText("Offline", { exact: true })).toBeVisible();
    await expect(
      card("Beta").getByText("Online", { exact: true }),
    ).toBeVisible();
    const time = alpha.locator(".pt-card-foot small").last();
    const stamp = await time.innerText();
    expect(stamp).not.toBe("Unknown");
    await page.reload();
    await expect(alpha.getByText("Offline", { exact: true })).toBeVisible();
    await expect(time).toHaveText(stamp);
    await page.unroute(path);
    await refresh();
    await expect(alpha.getByText("Online", { exact: true })).toBeVisible();
    expect(writes).toBe(0);
  });
});

test("Portal inventory groups aliases inside one organization and filters published fields", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    await page.route("**/api/portal/workspaces", async (route) => {
      const response = await route.fetch();
      const items = await response.json();
      await route.fulfill({
        response,
        json: items.map((item) => ({
          ...item,
          server_id: "node-1",
          platform: "Linux",
          environment: "staging",
          capabilities: ["logs"],
        })),
      });
    });
    await choose("Servers");
    const refresh = () =>
      page.locator(".pt-top").getByRole("button", { name: "Refresh" }).click();
    await refresh();
    const nodes = page
      .locator(".uiCard.pt-section")
      .filter({ hasText: "node-1" });
    await expect(nodes).toHaveCount(1);
    await expect(nodes.locator("details")).toHaveCount(2);
    await expect(nodes.getByRole("button")).toHaveCount(0);
    await page.getByLabel("Group by").selectOption("environment");
    await page
      .getByLabel("Filter", { exact: true })
      .selectOption({ label: "staging" });
    await page.getByLabel("Availability").selectOption("online");
    const search = page.getByPlaceholder(
      "Search workspaces, platforms and capabilities",
    );
    for (const q of ["linux", "logs"]) {
      await search.fill(q);
      await expect(nodes.locator("details")).toHaveCount(2);
    }
    await search.fill("Windows");
    await expect(nodes).toHaveCount(0);
    await search.clear();
    const alias = nodes.locator("details").filter({ hasText: "Beta" });
    await alias.locator("summary").click();
    await expect(
      alias.getByRole("button", { name: /Open workspace/ }),
    ).toBeVisible();
    const link = alias.getByRole("link", { name: /Beta service/ });
    await expect(link).toHaveAttribute("href", /^\/w\/[^/]+\/resources\/api$/);
    await expect(link.locator("small b")).toHaveText([
      "Local",
      "Process",
      "Default",
    ]);
    await link.click();
    await expect(page.locator(".pt-workspace .detailPage")).toContainText(
      "Beta service",
    );
    await page.goBack();
    await expect(page).toHaveURL(/\/servers$/);
  }));

test("Portal onboarding, languages and account changes isolate offline data", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    const refresh = () =>
      page.locator(".pt-top").getByRole("button", { name: "Refresh" }).click();
    let user = "";
    await page.route("**/api/portal/workspaces", async (route) => {
      const response = await route.fetch();
      const entries = await response.json();
      await route.fulfill({
        response,
        json: user
          ? entries.map((e) => ({
              ...e,
              organization_id: "team",
              organization_user: user,
              cache_ttl: 60,
            }))
          : [],
      });
    });
    await page.reload();
    await expect(page.locator(".pt-start")).toBeVisible();
    const language = page.locator(".pt-top .languageField select");
    const codes = await language
      .locator("option")
      .evaluateAll((options) => options.map((o) => o.value));
    expect(codes.length).toBeGreaterThanOrEqual(4);
    for (const code of [...codes, "en"]) {
      await language.selectOption(code);
      await expect(page.locator("html")).toHaveAttribute("lang", code);
    }
    user = "first";
    await choose("Settings");
    await page
      .locator(".pt-options")
      .getByRole("button", { name: "Preferences" })
      .click();
    await page.getByLabel("Keep last known status for offline viewing").check();
    await choose("Workspaces");
    await refresh();
    await page.getByTitle("Table", { exact: true }).click();
    await expect(page.locator(".pt-list")).toHaveCount(2);
    await page.getByTitle("Cards", { exact: true }).click();
    await expect(page.locator(".pt-list")).toHaveCount(0);
    const cached = () =>
      page.evaluate(
        () =>
          Object.keys(localStorage).filter(
            (key) => key.includes("offline") && key.includes("first"),
          ).length,
      );
    await expect.poll(cached).toBe(2);
    await page.route("**/api/portal/workspaces/*", (r) =>
      r.fulfill({ status: 503, json: {} }),
    );
    user = "second";
    await refresh();
    await expect.poll(cached).toBe(0);
    await expect(page.getByText("No status yet", { exact: true })).toHaveCount(
      2,
    );
    await page.unroute("**/api/portal/workspaces/*");
    await refresh();
    await expect(
      page.locator(".pt-card").getByText("Online", { exact: true }),
    ).toHaveCount(2);
  }));

test("Portal keeps icons, anchors workspace actions and adapts settings to tablet width", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    const toggle = page.getByRole("button", { name: "Toggle sidebar" });
    await toggle.click();
    await expect(page.locator(".pt-nav .brand svg")).toBeVisible();
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-expanded", "true");
    await choose("Workspaces");
    const options = page
      .getByRole("button", { name: "Workspace options" })
      .first();
    await options.click();
    await expect(page.getByRole("dialog").getByText("Copy link")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(options).toBeFocused();
    await choose("Administration");
    await page.setViewportSize({ width: 794, height: 854 });
    const nav = page.locator(".sectionRailPicker select");
    await expect(nav).toBeVisible();
    await expect(
      nav.locator("option[value=servers],option[value=workspaces]"),
    ).toHaveCount(0);
    await expect(page.locator(".sectionRail")).toBeHidden();
    const editor = page.getByRole("textbox", { name: "Configuration" });
    await expect(page.getByPlaceholder("Add field")).toHaveCount(0);
    const validate = page.getByRole("button", {
      name: "Validate",
      exact: true,
    });
    const save = page.getByRole("button", { name: "Save", exact: true });
    for (const [field, invalid] of [
      ["afs", "afs: asf"],
      ["max_parallel_operations", "max_parallel_operations: 0"],
      ["max_parallel_operations", "max_parallel_operations: 33"],
      ["max_parallel_operations", "max_parallel_operations: 1.5"],
      ["intervals.active", "intervals: {active: 0}"],
    ]) {
      await editor.fill("version: 1\n" + invalid);
      await validate.click();
      await expect(page.getByRole("alert")).toContainText(field);
      await expect(save).toBeDisabled();
    }
    await editor.fill("version: 1\norganization: Test\n");
    await expect(page.locator(".yamlEditor .key")).toHaveCount(2);
    await expect(page.getByLabel("Organization", { exact: true })).toHaveValue(
      "Test",
    );
    await validate.click();
    await expect(save).toBeEnabled();
    await expect(
      page.locator(".pt-options pre:not([aria-hidden])"),
    ).toHaveCount(0);
    await save.click();
    await expect(page.getByText("Saved", { exact: true })).toBeVisible();
    await expect(page.getByLabel("Compare with")).toBeVisible();
    await page.getByLabel("Compare with").selectOption({ index: 1 });
    await expect(
      page.locator(".pt-options pre:not([aria-hidden])"),
    ).toContainText("Test");
    await nav.selectOption("system");
    await expect(page.getByText("Database", { exact: true })).toBeVisible();
    await toggle.click();
    const mask = page.locator(".pt-mask");
    const color = await mask.evaluate(
      (el) => globalThis.getComputedStyle(el).backgroundColor,
    );
    await mask.hover({ position: { x: 650, y: 150 } });
    await expect(mask).toHaveCSS("background-color", color);
    await page.setViewportSize({ width: 1280, height: 854 });
    await expect(mask).toHaveCount(0);
    await choose("Settings");
    await expect(page.locator(".pt-options .languageField")).toBeVisible();
  }));

test("Portal map preserves a usable height and scrolls expanded filters independently", async ({
  page,
}) =>
  portalFixture(page, async () => {
    await page.locator(".pt-open").filter({ hasText: "Alpha" }).click();
    await page.getByRole("button", { name: "Map", exact: true }).click();
    const canvas = page.locator(".mapCanvas");
    await expect(canvas.locator(".mapCard").first()).toBeVisible();
    const filters = page.locator(".layout nav");
    for (const [width, height] of [
      [794, 854],
      [390, 780],
      [532, 505],
      [1440, 430],
      [1920, 1440],
    ]) {
      await page.setViewportSize({ width, height });
      if (width === 1440) {
        for (const group of await filters.locator("summary").all())
          await group.click();
        await expect
          .poll(() =>
            filters.locator(".navbody").evaluate((el) => {
              el.scrollTop = el.scrollHeight;
              return el.scrollTop;
            }),
          )
          .toBeGreaterThan(0);
      }
      await expect
        .poll(() => canvas.evaluate((el) => el.clientHeight))
        .toBeGreaterThan(height * 0.35);
      if (height <= 505) {
        const frame = await canvas.boundingBox();
        expect(frame.height).toBeGreaterThanOrEqual(360);
        await canvas.scrollIntoViewIfNeeded();
        await expect(canvas).toBeInViewport({ ratio: 0.99 });
        await page.evaluate(() => globalThis.scrollTo(0, 0));
        continue;
      }
      const layout = await page.locator(".layout").boundingBox();
      expect(layout.y + layout.height).toBeCloseTo(height, 0);
      const legend = await page.locator(".mapLegend").boundingBox();
      if (height > 540)
        expect(height - legend.y - legend.height).toBeLessThan(32);
      expect(
        await page.evaluate(
          () => globalThis.document.documentElement.scrollHeight,
        ),
      ).toBe(height);
    }
  }));

test("Portal explains expired confirmation, returns after SSO and never replays backup creation", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    const challenge = {
      status: 403,
      json: { code: "reauth_required", error: "Sign in again to continue." },
    };
    const login = page.getByRole("button", {
      name: "Continue with single sign-on",
    });
    await page.route("**/api/portal/config", (route) =>
      route.fulfill(challenge),
    );
    await choose("Administration");
    await expect(login).toBeVisible();
    await page.getByRole("button", { name: "Backups", exact: true }).click();
    let writes = 0;
    await page.route("**/api/portal/backups", (route) => {
      if (route.request().method() === "GET")
        return route.fulfill({ json: [] });
      writes++;
      return route.fulfill(challenge);
    });
    await page.getByRole("button", { name: "Create backup" }).click();
    await expect(login).toBeVisible();
    await expect(page.getByText("No entries")).toHaveCount(0);
    const token = await page.evaluate(() =>
      sessionStorage.getItem("portal.token"),
    );
    await page.route("**/api/portal/login", (route) =>
      route.fulfill({ contentType: "text/html", body: "<title>SSO</title>" }),
    );
    await login.click();
    await expect(page).toHaveURL(/\/api\/portal\/login$/);
    await page.goto(new URL("/#token=" + token, page.url()).href);
    await expect(
      page.getByRole("button", { name: "Create backup" }),
    ).toBeEnabled();
    await expect(page).toHaveURL(/\/administration\/backups$/);
    expect(writes).toBe(1);
  }));

test("Portal API links and search work from disk and from the server", async ({
  page: dashboard,
  context,
}) => {
  const page = await context.newPage();
  async function check(url) {
    await page.goto(url);
    const search = page.getByRole("searchbox");
    await search.fill("GET /api/portal/me");
    await expect(page.locator("li:visible")).toHaveText(["GET /api/portal/me"]);
    await search.fill("missing-route");
    await expect(page.getByRole("status")).toBeVisible();
    await search.clear();
    await expect(page.getByRole("status")).toBeHidden();
    for (const [name, field] of [
      ["OpenAPI 3.1", "openapi"],
      ["WebSocket events", "oneOf"],
    ]) {
      await page.getByRole("link", { name }).click();
      await expect(page.locator("body")).toContainText('"' + field + '"');
      await page.goBack();
    }
  }
  await check(
    new URL("../../../assets/portal.docs.html", import.meta.url).href,
  );
  await portalFixture(
    dashboard,
    async () => check(new URL("/docs", dashboard.url()).href),
    { docs: true },
  );
});

async function mockTeam(page) {
  await page.route("**/api/portal/me", async (route) => {
    const response = await route.fetch();
    await route.fulfill({
      response,
      json: { ...(await response.json()), team: true },
    });
  });
}

test("Portal access pickers keep IDs, multiple memberships and explicit grant states", async ({
  page,
}) =>
  portalFixture(page, async () => {
    await mockTeam(page);
    const writes = [];
    const directory = {
      users: [{ id: "sam", name: "Sam", roles: ["viewer"] }],
      groups: [{ id: "ops", name: "Operations" }],
      roles: [
        { id: "viewer", source: "builtin" },
        { id: "deploy", name: "Release manager" },
      ],
      actions: ["view", "start"],
    };
    await page.route("**/api/portal/admin", (route) => {
      if (route.request().method() === "GET")
        return route.fulfill({ json: directory });
      const payload = route.request().postDataJSON();
      writes.push(payload);
      return route.fulfill({
        json:
          payload.action === "effective"
            ? { allowed: true, allowed_by: ["account"], denied_by: [] }
            : {},
      });
    });
    const open = async (section) => {
      await page.goto(new URL("/administration/" + section, page.url()).href);
    };
    const drawer = page.getByRole("dialog");
    const pick = async (name, text) => {
      await drawer.getByRole("button", { name, exact: true }).click();
      const input = drawer.getByRole("combobox");
      await input.fill(text);
      await input.press("Enter");
    };
    await open("users");
    await page.getByRole("button", { name: /Sam/ }).click();
    await pick("Roles", "Release manager");
    await pick("Groups", "Operations");
    await pick("Workspace", "Alpha");
    await pick("Resource", "Alpha service");
    await pick("Action", "Start");
    await drawer.getByRole("button", { name: "Check permission" }).click();
    await expect(drawer.getByText("Allow", { exact: true })).toBeVisible();
    expect(writes[0].value).toMatchObject({
      id: "sam",
      resource: "api",
      action: "start",
    });
    expect(writes[0].value.workspace).toBeTruthy();
    expect(writes[0].value.workspace).not.toBe("Alpha");
    await pick("Workspace", "Beta");
    await expect(drawer.getByText("Allow", { exact: true })).toHaveCount(0);
    await drawer.getByRole("button", { name: "Save" }).click();
    await expect(drawer).toHaveCount(0);
    expect(writes[1].value).toMatchObject({
      roles: ["viewer", "deploy"],
      groups: ["ops"],
    });
    await open("roles");
    await page
      .locator(".pt-options")
      .getByRole("button", { name: "Add", exact: true })
      .click();
    await drawer.getByLabel("Identifier", { exact: true }).fill("custom");
    await drawer.getByRole("button", { name: "Add rule" }).click();
    await pick("Workspace", "Alpha");
    await pick("Profile", "future");
    await pick("Named action ID", "publish");
    const row = drawer.getByRole("radiogroup", { name: "Start", exact: true });
    for (const name of ["Allow", "Inherit", "Deny"]) {
      const input = row.getByRole("radio", { name });
      await input.check();
      await expect(input).toBeChecked();
    }
    await drawer
      .getByRole("radiogroup", { name: "action:publish" })
      .getByRole("radio", { name: "Allow" })
      .check();
    await drawer.getByRole("button", { name: "Save" }).click();
    await expect(drawer).toHaveCount(0);
    expect(writes[2].value).toEqual({
      id: "custom",
      name: "",
      disabled: false,
      grants: [
        {
          workspace: writes[0].value.workspace,
          profile: "future",
          resource: "*",
          allow: ["action:publish"],
          deny: ["start"],
        },
      ],
    });
  }));

test("Portal workspace modal offers suggestions and preserves custom metadata", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    await choose("Workspaces");
    await page.setViewportSize({ width: 794, height: 854 });
    const dialog = page.getByRole("dialog");
    await page
      .getByRole("button", { name: "Add workspace", exact: true })
      .click();
    await expect(dialog).toContainText("ws portal catalog workspace add");
    await dialog.getByLabel("Connection").selectOption("remote");
    const bounds = await dialog.boundingBox();
    expect(Math.abs(bounds.x * 2 + bounds.width - 794)).toBeLessThan(2);
    await expect(dialog.getByLabel("Server URL")).toBeVisible();
    await page.keyboard.press("Escape");
    const edit = async (name) => {
      await page
        .locator(".pt-card")
        .filter({ hasText: name })
        .getByRole("button", { name: "Workspace options" })
        .click();
      await page.getByRole("button", { name: "Edit", exact: true }).click();
      await expect(dialog).toHaveAccessibleName("Edit workspace");
    };
    const pick = async (label, text) => {
      await dialog.getByRole("button", { name: label, exact: true }).click();
      const input = dialog.getByRole("combobox", { name: /Search/ });
      await input.fill(text);
      await input.press("Enter");
    };
    await edit("Alpha");
    await pick("Owner", "Operations");
    await pick("Environment", "stag");
    await pick("Platform", "Linux");
    await dialog
      .getByRole("combobox", { name: "Icon", exact: true })
      .selectOption("database");
    await dialog.getByLabel("Color", { exact: true }).fill("#226688");
    await pick("Capabilities", "logs");
    await pick("Capabilities", "custom-feature");
    await dialog.getByRole("button", { name: "Remove logs" }).click();
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(
      page.locator(".pt-card").filter({ hasText: "Alpha" }),
    ).toContainText("Operations");
    await page.setViewportSize({ width: 390, height: 700 });
    await edit("Alpha");
    await expect(
      dialog.getByRole("button", { name: "Environment" }),
    ).toHaveText("staging");
    await expect(
      dialog.getByRole("button", { name: "Remove custom-feature" }),
    ).toBeVisible();
    await expect(
      dialog.getByRole("combobox", { name: "Icon", exact: true }),
    ).toHaveValue("database");
    await expect(dialog.getByLabel("Color", { exact: true })).toHaveValue(
      "#226688",
    );
    expect(await dialog.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(
      0,
    );
    await page.keyboard.press("Escape");
    await edit("Beta");
    await pick("Owner", "Oper");
    await expect(dialog.getByRole("button", { name: "Owner" })).toHaveText(
      "Operations",
    );
  }));

test("Personal offers the agent on local workspace cards and rejects invalid tokens", async ({
  page,
}) =>
  portalFixture(page, async () => {
    await page.goto(new URL("/workspaces", page.url()).href);
    await page
      .getByRole("button", { name: "Workspace options" })
      .first()
      .click();
    await page
      .getByRole("button", { name: "Connect workspace to Team" })
      .click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Server URL").fill("http://127.0.0.1:1");
    await dialog.getByLabel("Workspace join token").fill("env:KEY");
    await dialog.getByRole("checkbox").check();
    await dialog.getByRole("button", { name: "Connect", exact: true }).click();
    await expect(dialog.getByRole("alert")).toContainText("join token");
  }));

test("Organization connections distinguish pairing from a connected account", async ({
  page,
}) =>
  portalFixture(page, async () => {
    await page.route("**/api/portal/organizations", (route) =>
      route.fulfill({
        json: [
          {
            id: "first",
            name: "Design",
            url: "https://design.example.org",
            connected: false,
          },
          {
            id: "second",
            name: "Engineering",
            url: "https://engineering.example.org",
            connected: true,
          },
        ],
      }),
    );
    await page.goto(new URL("/settings/organizations", page.url()).href);
    await expect(
      page.getByRole("heading", { name: "Organization connections" }),
    ).toBeVisible();
    const waiting = page
      .locator(".organizationConnection")
      .filter({ hasText: "Design" });
    const connected = page
      .locator(".organizationConnection")
      .filter({ hasText: "Engineering" });
    await expect(waiting.getByRole("status")).toHaveText("Awaiting code");
    await expect(
      waiting.getByRole("link", { name: "Open team profile" }),
    ).toHaveAttribute("href", "https://design.example.org/settings/profile");
    await expect(connected.getByRole("status")).toHaveText("Connected");
    await expect(
      connected.getByRole("button", { name: "Overview" }),
    ).toBeVisible();
    await expect(connected.getByPlaceholder("Pairing code")).toHaveCount(0);
    for (const width of [1280, 652, 375]) {
      await page.setViewportSize({ width, height: 854 });
      for (const card of [waiting, connected]) {
        expect(
          await card.evaluate((el) => el.scrollWidth <= el.clientWidth),
        ).toBe(true);
      }
    }
    const url = page.getByLabel("Server URL");
    await expect(url).toHaveCount(0);
    await page.getByRole("button", { name: "Add organization" }).click();
    await expect(url).toBeVisible();
    await page.getByRole("button", { name: "Cancel" }).click();
    await expect(url).toHaveCount(0);
  }));

test("Portal keeps agent tokens out of organization pairing requests", async ({
  page,
}) =>
  portalFixture(page, async () => {
    await page.route("**/api/portal/organizations", (route) =>
      route.fulfill({
        json: [{ id: "demo", name: "Demo", url: "https://demo.example.org" }],
      }),
    );
    const requests = [];
    await page.route("**/api/portal/organizations/demo/session", (route) => {
      requests.push(route.request().postDataJSON());
      return route.fulfill({ json: { connected: true } });
    });
    await page.goto(new URL("/settings/organizations", page.url()).href);
    const input = page.getByPlaceholder("Pairing code");
    const connect = page.getByRole("button", { name: "Connect", exact: true });
    await input.fill(" join.test.value ");
    await connect.click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("https://demo.example.org");
    await expect(dialog.getByLabel("Workspace join token")).toHaveValue(
      "join.test.value",
    );
    const submit = dialog.getByRole("button", { name: "Connect", exact: true });
    await expect(submit).toBeDisabled();
    const joins = [];
    await page.route("**/api/portal/workspaces/*/agent", (route) => {
      joins.push(route.request().postDataJSON());
      return route.fulfill({ json: { online: false } });
    });
    await dialog.locator("select").selectOption({ index: 1 });
    await expect(submit).toBeDisabled();
    await dialog.getByRole("checkbox").check();
    await submit.click();
    await expect(dialog).toHaveCount(0);
    expect(joins).toEqual([
      { url: "https://demo.example.org", token: "join.test.value" },
    ]);
    await expect(input).toHaveValue("");
    expect(requests).toEqual([]);
    await input.fill("a".repeat(64));
    await connect.click();
    await expect.poll(() => requests).toEqual([{ code: "a".repeat(64) }]);
  }));

test("API token details adapt to the viewport without losing the open record", async ({
  page,
}) =>
  portalFixture(page, async () => {
    await mockTeam(page);
    await page.route("**/api/portal/admin", (route) =>
      route.fulfill({
        json: {
          tokens: [{ id: "sample", name: "Automation", expires: 1900000000 }],
        },
      }),
    );
    await page.setViewportSize({ width: 1512, height: 854 });
    await page.goto(new URL("/administration/tokens", page.url()).href);
    const record = page.getByRole("button", { name: /Automation/ });
    await record.focus();
    await record.press("Enter");
    const dialog = page.getByRole("dialog", { name: "API tokens" });
    await expect(dialog).toContainText("Automation");
    await expectCentered(page);
    await page.setViewportSize({ width: 652, height: 854 });
    await expect(dialog).toHaveCSS("height", "854px");
    await expect(dialog).toContainText("Automation");
    await page.keyboard.press("Escape");
    await expect(record).toBeFocused();
  }));

test("Portal keeps pickers in view and revokes only pending join tokens", async ({
  page,
}) =>
  portalFixture(page, async () => {
    await mockTeam(page);
    await page.setViewportSize({ width: 652, height: 854 });
    await page.goto(new URL("/servers", page.url()).href);
    const pending = [
      { id: "one", name: "Demo", expires: Date.now() / 1000 + 600 },
    ];
    await page.route("**/api/portal/enrollments", (route) =>
      route.fulfill({
        json: { token: "join.test.value", expires: pending[0].expires },
      }),
    );
    await page.route("**/api/portal/admin", (route) =>
      route.fulfill({ json: { tokens: [], enrollments: pending } }),
    );
    await page.route("**/api/portal/enrollments/one/pending", (route) => {
      expect(route.request().method()).toBe("DELETE");
      pending.pop();
      return route.fulfill({ json: { ok: true } });
    });
    await page.getByRole("button", { name: "Add workspace" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Connection").selectOption("reverse");
    await dialog.getByLabel("Name", { exact: true }).fill("Demo");
    const scroll = () =>
      dialog.evaluate((el) => [el.scrollHeight, el.scrollTop]);
    const initial = await scroll();
    for (const name of ["Environment", "Platform"]) {
      await dialog.getByRole("button", { name, exact: true }).click();
      const menu = dialog.locator(".pickerMenu");
      await expect(menu).toBeInViewport({ ratio: 1 });
      expect(await scroll()).toEqual(initial);
      await dialog.getByRole("combobox", { name: /Search/ }).press("Escape");
    }
    await dialog.getByRole("button", { name: "Create token" }).click();
    await expect(
      dialog.getByRole("button", { name: "Copy", exact: true }),
    ).toBeVisible();
    await expect(dialog).toContainText("Connect workspace to Team");
    await dialog.locator("summary").click();
    await expect(dialog.locator("code").last()).toHaveText(
      `ws portal catalog join ${new URL(page.url()).origin} --workspace ./workspace.yaml --token env:WS_JOIN_TOKEN`,
    );
    await dialog.getByRole("button", { name: "Agent join tokens" }).click();
    await expect(page.locator("body")).not.toContainText("join.test.value");
    const ticket = page.locator(".record").filter({ hasText: "Demo" });
    const revoke = ticket.getByRole("button", { name: "Revoke" });
    await revoke.click();
    const prompt = page.getByRole("dialog", { name: /Revoke token/ });
    await prompt.getByRole("button", { name: "Cancel" }).click();
    await expect(ticket).toBeVisible();
    await revoke.click();
    await prompt.getByRole("button", { name: "Revoke token" }).click();
    await expect(ticket).toHaveCount(0);
    expect(pending).toHaveLength(0);
  }));

test("Portal selection keeps cards in place", async ({ page }) =>
  portalFixture(page, async (choose) => {
    await choose("Workspaces");
    const card = page.locator(".pt-card").filter({ hasText: "Alpha" });
    const checkbox = card.getByRole("checkbox");
    await expect(checkbox).toBeEnabled();
    await card.evaluate((el) => el.ownerDocument.fonts.ready);
    for (const width of [390, 652, 901, 1280]) {
      await page.setViewportSize({ width, height: 854 });
      const before = await card.boundingBox();
      await checkbox.check();
      await expect(page.locator(".batch")).toBeInViewport();
      expect(await card.boundingBox()).toEqual(before);
      await page.getByRole("button", { name: "Clear selection" }).click();
      await expect(checkbox).not.toBeChecked();
    }
  }));

test("Portal About shows the installed version offline and retries release checks", async ({
  page,
}) =>
  portalFixture(page, async (choose) => {
    let latest = null;
    await page.route("**/api/portal/about/latest", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify(latest),
      }),
    );
    await choose("Administration");
    await page.setViewportSize({ width: 532, height: 764 });
    await page
      .locator(".sectionRailPicker select")
      .selectOption({ label: "About" });
    await expect(page).toHaveURL(/\/administration\/about$/);
    await expect(
      page.getByText(/Installed version · v\d+\.\d+\.\d+/),
    ).toBeVisible();
    await expect(page.getByText("Could not check for updates")).toBeVisible();
    latest = {
      version: "1.10.0",
      update: true,
      published: "2026-12-01T00:00:00Z",
    };
    const check = page.getByRole("button", { name: "Check for updates" });
    await check.click();
    await expect(page.getByText("Update available")).toBeVisible();
    await expect(
      page.getByRole("link", { name: "Release notes" }),
    ).toHaveAttribute(
      "href",
      "https://github.com/hoknie/workstations/releases/tag/v1.10.0",
    );
    await page.setViewportSize({ width: 1440, height: 900 });
    await expect(page.locator(".sectionRail").getByText("About")).toBeVisible();
    latest = { version: "0.1.0", update: false };
    await check.press("Enter");
    await expect(page.getByText("No newer stable release")).toBeVisible();
  }));

test("Portal reloads offline with read-only snapshots and reconnects", async ({
  page,
  context,
}) =>
  portalFixture(page, async (choose) => {
    await choose("Settings");
    await page
      .locator(".pt-options")
      .getByRole("button", { name: "Preferences" })
      .click();
    await page.getByLabel("Keep last known status for offline viewing").check();
    await expect
      .poll(() =>
        page.evaluate(
          async () =>
            navigator.serviceWorker.controller &&
            (await globalThis.caches.match("/portal.js")) &&
            JSON.parse(sessionStorage.getItem("portal.offlineIndex"))?.filter(
              ({ key }) =>
                JSON.parse(localStorage.getItem(key))?.data?.services?.length,
            ).length === 2,
        ),
      )
      .toBe(true);
    const banner = page.getByRole("status").filter({ hasText: "Offline" });
    await context.setOffline(true);
    await expect(banner).toBeVisible();
    await expect(page.locator("main section")).toHaveCount(2);
    await page.setViewportSize({ width: 532, height: 764 });
    await page.reload();
    await expect(banner).toContainText("Read only");
    await expect(page.getByText("Alpha service")).toBeVisible();
    await expect(page.getByText("Beta service")).toBeVisible();
    await expect(page.getByRole("button")).toHaveCount(1);
    expect(
      await page.evaluate(async () =>
        (
          await (
            await globalThis.caches.open("workstation-portal-shell")
          ).keys()
        )
          .map((r) => new URL(r.url).pathname)
          .sort(),
      ),
    ).toEqual(["/", "/portal.css", "/portal.js"]);
    await page.evaluate(() => {
      const [{ key, ttl }] = JSON.parse(
        sessionStorage.getItem("portal.offlineIndex"),
      );
      const old = JSON.parse(localStorage.getItem(key));
      old.updated = Date.now() / 1000 - ttl + 0.5;
      localStorage.setItem(key, JSON.stringify(old));
      globalThis.dispatchEvent(new Event("pageshow"));
    });
    await expect(page.locator("main section")).toHaveCount(1);
    await page.getByRole("button", { name: "Retry" }).click();
    await expect(banner).toBeVisible();
    await context.setOffline(false);
    await expect(banner).toHaveCount(0);
    await page.getByRole("button", { name: "Clear offline data" }).click();
    await expect
      .poll(() =>
        page.evaluate(
          async () =>
            !sessionStorage.getItem("portal.offlineIndex") &&
            !(await globalThis.caches.match("/portal.js")) &&
            !Object.keys(localStorage).some((k) => k.includes("offline")),
        ),
      )
      .toBe(true);
  }));

test("Portal paired browser opens offline without a session token or another pairing code", async ({
  page,
  context,
}) =>
  portalFixture(page, async (choose, pairBrowser) => {
    const origin = new URL(page.url()).origin;
    await page.goto(origin + "/settings/preferences#pair=" + pairBrowser());
    const enable = page.getByLabel(
      "Keep last known status for offline viewing",
    );
    await enable.check();
    await expect
      .poll(() =>
        page.evaluate(
          async () =>
            navigator.serviceWorker.controller &&
            (await globalThis.caches.match("/portal.js")) &&
            JSON.parse(
              localStorage.getItem("portal.personalSummaries"),
            )?.filter(
              ({ key }) =>
                JSON.parse(localStorage.getItem(key))?.data?.services?.length,
            ).length === 2,
        ),
      )
      .toBe(true);
    expect(
      await page.evaluate(() => sessionStorage.getItem("portal.token")),
    ).toBeNull();
    await context.setOffline(true);
    await expect(page.getByText("Alpha service")).toBeVisible();
    await page.reload();
    const checkOffline = async (tab) => {
      await expect(tab.getByText("Offline · Read only")).toBeVisible();
      await expect(tab.getByText("Alpha service")).toBeVisible();
      await expect(
        tab.getByText(/Failed to fetch|ws portal browser pair/),
      ).toHaveCount(0);
    };
    await checkOffline(page);
    const tab = await context.newPage();
    await tab.goto(origin + "/settings/preferences");
    await checkOffline(tab);
    await context.setOffline(false);
    await expect(enable).toBeChecked();
    await expect(tab.locator("#portal-nav")).toBeVisible();
    await tab.close();
    await page.route("**/browser/session", (route) =>
      route.fulfill({ status: 403 }),
    );
    await page.reload();
    await expect(page.getByLabel("One-time code")).toBeVisible();
    await expect(page.getByText("Alpha service")).toHaveCount(0);
    expect(
      await page.evaluate(() =>
        localStorage.getItem("portal.personalSummaries"),
      ),
    ).toBeNull();
  }));

test("Portal distinguishes workspace availability from the Team connection", async ({
  page,
}) =>
  portalFixture(page, async () => {
    let agent = { online: false, stopped: true };
    await page.route("**/api/portal/workspaces", async (route) => {
      const response = await route.fetch();
      const entries = await response.json();
      await route.fulfill({
        response,
        json: entries.map((e) => (e.name === "Alpha" ? { ...e, agent } : e)),
      });
    });
    await page.setViewportSize({ width: 532, height: 764 });
    await page.goto(new URL("/workspaces", page.url()).href);
    const alpha = page.locator(".pt-card").filter({ hasText: "Alpha" });
    await expect(alpha.getByText("Online", { exact: true })).toBeVisible();
    await expect(
      alpha.getByText("Team: Offline", { exact: true }),
    ).toBeVisible();
    await expect(
      page
        .locator(".pt-card")
        .filter({ hasText: "Beta" })
        .getByText(/^Team:/),
    ).toHaveCount(0);
    await page.getByTitle("Table", { exact: true }).click();
    await expect(
      page.locator(".pt-list").getByText("Team: Offline"),
    ).toBeVisible();
    await page.setViewportSize({ width: 1440, height: 900 });
    for (const [online, label] of [
      [false, "Team: Connecting..."],
      [true, "Team: Connected"],
    ]) {
      agent = { online, stopped: false };
      await page
        .locator(".pt-top")
        .getByRole("button", { name: "Refresh" })
        .click();
      await expect(alpha.getByText(label, { exact: true })).toBeVisible();
    }
  }));
