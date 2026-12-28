import { createServer } from "node:http";
import { join } from "node:path";
import { expect, test as base } from "playwright/test";

import { dialog, finish } from "./processes.mjs";
import {
  chooseBindingScope,
  chooseProfile,
  manyEnvironments,
  openTab,
  readPids,
  waitForStart,
  withStack,
} from "./stack.mjs";

// The full graph includes a shared dependency, cross-environment edges,
// an isolated node and a namespaced infrastructure ID.
const workspace = `
version: 1
name: Map tests
tags:
  groups:
    core: {name: Core}
  services:
    backend: {name: Backend tag}
scopes:
  default: east
  registry:
    east: {type: local, name: East, read_only: false}
    west: {type: local, name: West, read_only: false}
    empty: {type: local, name: Unused, read_only: false}
default_profile: test
profiles:
  test:
    scope: east
    overrides:
      services:
        web: {scope: west}
        jobs: {scope: west}
      infrastructure:
        queue: {scope: west}
  together: {scope: west}
services:
  db:
    name: Database
    tags: [core, backend]
    control: {local: {read_only: false, run: 'echo $$ >> db.pids && exec sleep 180'}}
  api:
    name: Backend
    tags: [core, backend]
    source_dir: src/api
    dependencies: [db]
    control: {local: {read_only: false, run: 'echo $$ >> api.pids && exec sleep 180'}}
  web:
    name: Website
    tags: [core]
    dependencies: [api, db]
    control: {local: {read_only: false, run: 'exec sleep 180'}}
  jobs:
    name: Jobs
    dependencies: [web, i:queue]
    control: {command: 'true'}
  solo:
    name: Standalone
    tags: [backend]
    control: {local: {read_only: false, run: 'echo $$ >> solo.pids && exec sleep 180'}}
infrastructure:
  queue:
    name: Queue
    control: {command: 'true'}
`;
const test = base.extend({
  stack: async ({ context }, use) =>
    withStack(workspace, ["db"], async ({ address, cwd, ws }) => {
      await waitForStart(join(cwd, "db.pids"));
      await use({
        open: () => openTab(context, address),
        status: () => JSON.parse(ws("status", "--json")).services,
        pids: (id) => readPids(join(cwd, id + ".pids")),
      });
    }),
});
const titles = {
  api: "Backend",
  db: "Database",
  jobs: "Jobs",
  solo: "Standalone",
  web: "Website",
  "i:queue": "Queue",
};
const all = Object.keys(titles);
const east = ["api", "db", "solo"];
const west = ["jobs", "web", "i:queue"];
const groups = { "": all, east, west, empty: [] };
const links = [
  ["api", "db"],
  ["web", "api"],
  ["web", "db"],
  ["jobs", "web"],
  ["jobs", "i:queue"],
];
const button = (page, name) => page.getByRole("button", { name, exact: true });
const scope = (page) => page.locator(".navbody .pickerTrigger");
const profile = (page) => page.locator("nav .profileTrigger");
const picker = (page) => page.locator(".mapToolbar select");
const canvas = (page) => page.locator(".mapCanvas");
const card = (page, id) => button(page, "Details - " + id);
const status = (page, id, value) =>
  expect(card(page, id).locator(".badge")).toHaveText(value);
const map = async (page) => {
  await button(page, "Map").click();
  await expect(page.locator(".resourceMap h1")).toHaveText("Dependency map");
};
const visibleLinks = (ids) =>
  links.filter(([a, b]) => ids.includes(a) && ids.includes(b));
async function graph(page, env = "", ids = groups[env]) {
  const edges = visibleLinks(ids);
  await expect(scope(page)).toHaveJSProperty("value", env);
  await expect(page.locator(".resourceMap > p")).toHaveText(
    "Resources - " + ids.length + " - Links - " + edges.length,
  );
  await expect(page.locator(".mapCard-app")).toHaveCount(
    ids.filter((id) => !id.startsWith("i:")).length,
  );
  await expect(page.locator(".mapCard-docker")).toHaveCount(
    ids.includes("i:queue") ? 1 : 0,
  );
  await expect(canvas(page).getByText("No resources to display")).toHaveCount(
    ids.length ? 0 : 1,
  );
  await expect
    .poll(() =>
      picker(page)
        .locator("option")
        .evaluateAll((options) => options.map((o) => o.value).sort()),
    )
    .toEqual(["", ...ids].sort());
  for (const id of ids)
    await expect(card(page, id).locator("strong")).toHaveText(titles[id]);
  await expect(canvas(page).locator(".react-flow__edge")).toHaveCount(
    edges.length,
  );
  for (const [source, target] of edges) {
    const edge = canvas(page).getByLabel(
      titles[source] + " depends on " + titles[target],
      {
        exact: true,
      },
    );
    await expect(edge.locator(".react-flow__edge-path")).toHaveAttribute(
      "d",
      /^M/,
    );
    await expect(edge.locator(".react-flow__edge-path")).toHaveAttribute(
      "marker-end",
      /url/,
    );
  }
}
async function openEnvironment(page) {
  if (!(await scope(page).isVisible()))
    await page.locator("nav .mobile").click();
  await scope(page).click();
}
async function chooseEnvironment(page, env) {
  await openEnvironment(page);
  await page.locator('.navbody [role=option][data-id="' + env + '"]').click();
}
async function select(page, env) {
  await chooseEnvironment(page, env);
  await graph(page, env);
}
async function detail(page, id) {
  await expect(page.locator(".detailPage h1")).toHaveText(titles[id]);
  const params = new URL(page.url()).searchParams;
  expect(params.get("view")).toBe("map");
  expect(params.get("resource")).toBe(id);
}
for (const from of Object.keys(groups))
  for (const to of Object.keys(groups)) {
    test(
      "environment " + (from || "all") + " to " + (to || "all") + " and reset",
      async ({ stack }) => {
        const { page } = await stack.open();
        await map(page);
        await select(page, from);
        await select(page, to);
        await openEnvironment(page);
        const options = page.locator(".navbody [role=option]");
        await expect(options.locator("strong")).toHaveText([
          "All environments",
          "East",
          "Unused",
          "West",
        ]);
        await expect(options.locator("small")).toHaveText([
          "(3)",
          "(0)",
          "(3)",
        ]);
        await page.keyboard.press("Escape");
        await select(page, "");
        expect(
          stack
            .status()
            .filter((s) => s.state === "running")
            .map((s) => s.name),
        ).toEqual(["db"]);
      },
    );
  }
for (const id of all) {
  for (const env of ["", east.includes(id) ? "east" : "west"]) {
    test(
      "navigate " + id + " from " + (env || "all") + " and restore the map",
      async ({ stack }) => {
        const { page } = await stack.open();
        await map(page);
        await select(page, env);
        await card(page, id).click();
        await button(page, "Open resource details").click();
        await detail(page, id);
        await page.reload();
        await detail(page, id);
        await button(page, "Back to map").click();
        await graph(page, env);
        await page.goForward();
        await detail(page, id);
        await page.goBack();
        await graph(page, env);
      },
    );
  }
  test(
    "highlight immediate neighbors of " + id + " by hover and selection",
    async ({ stack }) => {
      const { page } = await stack.open();
      await map(page);
      await graph(page);
      const neighbors = links.filter((edge) => edge.includes(id)).flat();
      const muted = all.filter((n) => n !== id && !neighbors.includes(n));
      async function highlight() {
        await expect(page.locator(".mapActive .mapCard strong")).toHaveText(
          titles[id],
        );
        await expect(page.locator(".mapMuted")).toHaveCount(muted.length);
        for (const name of muted)
          await expect(
            page.locator(".mapMuted").getByText(titles[name], { exact: true }),
          ).toBeVisible();
      }
      await card(page, id).hover();
      await highlight();
      await page.locator(".resourceMap h1").hover();
      await expect(page.locator(".mapActive,.mapMuted")).toHaveCount(0);
      await picker(page).selectOption(id);
      await highlight();
      await page.getByTitle("Fit map", { exact: true }).click();
      await expect(picker(page)).toHaveValue("");
      await expect(page.locator(".mapActive,.mapMuted")).toHaveCount(0);
    },
  );
}

test("follow dependencies and reverse links, then return directly to the filtered map", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await map(page);
  await select(page, "west");
  await card(page, "jobs").click();
  await button(page, "Open resource details").click();
  for (const id of ["web", "api", "db", "web"]) {
    await page
      .locator(".relatedResource")
      .getByText(titles[id], { exact: true })
      .click();
    await detail(page, id);
  }
  await button(page, "Back to map").click();
  await graph(page, "west");
});

test("compact menu and direct infrastructure URL", async ({ stack }) => {
  const { page } = await stack.open();
  await page.setViewportSize({ width: 390, height: 780 });
  const sections = page.getByRole("combobox", { name: "Sections" });
  await sections.selectOption("map");
  await select(page, "west");
  await card(page, "i:queue").press("Enter");
  await button(page, "Open resource details").click();
  await detail(page, "i:queue");
  const url = page.url();
  await sections.selectOption("map");
  await graph(page, "west");
  await page.goto(url);
  await detail(page, "i:queue");
  await button(page, "Back to map").click();
  await graph(page, "west");
  await expect
    .poll(() =>
      page.evaluate(() => globalThis.document.documentElement.scrollWidth),
    )
    .toBeLessThanOrEqual(390);
});

const edits = ["keep", "change", "reset"];
for (const first of edits)
  for (const second of edits) {
    for (const [mask, label] of [
      "neither",
      "first",
      "second",
      "both",
    ].entries()) {
      test(
        "offline map filters " + first + " / " + second + " - reload " + label,
        async ({ stack }) => {
          const tabs = await Promise.all([stack.open(), stack.open()]);
          await Promise.all(
            tabs.map(async (tab, i) => {
              const { page } = tab;
              await map(page);
              const initial = i ? "west" : "east";
              const edit = [first, second][i];
              const next =
                edit === "reset"
                  ? ""
                  : edit === "change"
                    ? i
                      ? "east"
                      : "empty"
                    : initial;
              await select(page, initial);
              await tab.interrupt();
              if (edit !== "keep") await select(page, next);
              if (mask & (1 << i)) await tab.reload();
              await tab.reconnect();
              await graph(page, next);
              await expect(profile(page)).toBeEnabled();
              if (next !== "empty")
                await status(
                  page,
                  next === "west" ? "jobs" : "db",
                  next === "west" ? "Manual" : "Running",
                );
            }),
          );
        },
      );
    }
  }

const viewport = (page) =>
  canvas(page)
    .locator(".react-flow__viewport")
    .evaluate((el) => {
      const { a, e, f } = new globalThis.DOMMatrixReadOnly(
        globalThis.getComputedStyle(el).transform,
      );
      return { zoom: a, x: e, y: f };
    });
async function zoomIn(page) {
  const start = await viewport(page);
  await page.getByTitle("Zoom in", { exact: true }).click();
  await expect
    .poll(async () => (await viewport(page)).zoom)
    .toBeGreaterThan(start.zoom);
  return viewport(page);
}
async function changeState(page, action, id) {
  await button(page, action + " " + titles[id]).click();
  await finish(page);
}
for (const mode of ["online", "offline", "offline-reload", "twice"]) {
  for (const env of ["", "east", "west", "empty"]) {
    test(
      "live lifecycle - " + (env || "all") + " - " + mode,
      async ({ stack }) => {
        const [observer, { page: editor }] = await Promise.all([
          stack.open(),
          stack.open(),
        ]);
        const { page } = observer;
        await map(page);
        await select(page, env);
        const visible = groups[env].includes("api");
        if (visible) await status(page, "api", "Stopped");
        const initial = env === "empty" ? null : await zoomIn(page);
        for (const action of ["Start", "Restart", "Stop"]) {
          if (mode !== "online") {
            await observer.interrupt();
            if (mode === "offline-reload") await observer.reload();
          }
          await changeState(editor, action, "api");
          if (mode !== "online") {
            if (visible && mode !== "offline-reload")
              await status(
                page,
                "api",
                action === "Start" ? "Stopped" : "Running",
              );
            await observer.reconnect();
            if (mode === "twice") {
              await observer.interrupt();
              await observer.reconnect();
            }
          }
          await graph(page, env);
          if (visible) {
            await status(
              page,
              "api",
              action === "Stop" ? "Stopped" : "Running",
            );
            await status(page, "db", "Running");
          }
          if (initial && mode !== "offline-reload")
            expect(await viewport(page)).toEqual(initial);
        }
        expect(new Set(stack.pids("api")).size).toBe(2);
        expect(stack.pids("db")).toHaveLength(1);
        await select(page, "");
        await status(page, "api", "Stopped");
      },
    );
  }
}

async function bind(page, env) {
  const row = page
    .locator(".row")
    .filter({ has: button(page, "Details - api") });
  await row.locator(".target").click();
  const form = page.locator(".binding");
  if (env) {
    await chooseBindingScope(page, env);
    await button(page, "Apply").click();
  } else await button(page, "Reset binding").click();
  await expect(form.getByRole("status")).toHaveText(
    env ? "Binding applied" : "Profile settings restored",
  );
  await button(page, "Close").click();
}
for (const mode of ["online", "offline", "offline-reload"]) {
  for (const env of ["", "east", "west", "empty"]) {
    test(
      "move a resource and restore its binding - " +
        (env || "all") +
        " - " +
        mode,
      async ({ stack }) => {
        const [observer, { page: editor }] = await Promise.all([
          stack.open(),
          stack.open(),
        ]);
        const { page } = observer;
        await map(page);
        await select(page, env);
        if (env === "east") await picker(page).selectOption("api");
        for (const dest of ["west", "empty", ""]) {
          if (mode !== "online") await observer.interrupt();
          await bind(editor, dest);
          if (mode === "offline-reload") await observer.reload();
          if (mode !== "online") await observer.reconnect();
          const expected =
            env && dest
              ? [
                  ...groups[env].filter((id) => id !== "api"),
                  ...(env === dest ? ["api"] : []),
                ]
              : groups[env];
          await graph(page, env, expected);
          await expect(picker(page)).toHaveValue("");
          await expect(page.locator(".mapActive")).toHaveCount(0);
        }
      },
    );
  }
}

test("list and map share environment filters within each profile", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await page.getByRole("searchbox", { name: "Find resource" }).fill("Database");
  await map(page);
  await graph(page);
  await select(page, "east");
  await chooseProfile(page, "together");
  await dialog(page).getByRole("button", { name: "Without restart" }).click();
  await expect(profile(page)).toHaveJSProperty("value", "together");
  await graph(page);
  await chooseEnvironment(page, "west");
  await graph(page, "west", all);
  await chooseProfile(page, "test");
  await button(page, "Without restart").click();
  await expect(profile(page)).toHaveJSProperty("value", "test");
  await graph(page, "east");
  await button(page, "Resources").click();
  await expect(scope(page)).toHaveJSProperty("value", "east");
  await expect(
    page.getByRole("searchbox", { name: "Find resource" }),
  ).toHaveValue("Database");
  await map(page);
  await graph(page, "east");
});

test("keyboard focus, panning, zoom and fit survive a reconnect without changing edges", async ({
  stack,
}) => {
  const tab = await stack.open();
  const { page } = tab;
  await map(page);
  await graph(page);
  const start = await viewport(page);
  const zoomed = await zoomIn(page);
  for (const side of ["left", "right"]) {
    const handle = canvas(page)
      .locator(".react-flow__handle-" + side)
      .first();
    await expect(handle).toHaveCSS("width", "8px");
    await expect(handle).toHaveCSS("height", "8px");
  }
  const pane = canvas(page).locator(".react-flow__pane");
  const bounds = await pane.boundingBox();
  await page.mouse.move(bounds.x + 12, bounds.y + 12);
  await page.mouse.down();
  await page.mouse.move(bounds.x + 90, bounds.y + 42, { steps: 6 });
  await page.mouse.up();
  await expect.poll(async () => (await viewport(page)).x).not.toBe(zoomed.x);
  const moved = await viewport(page);
  await tab.interrupt();
  await tab.reconnect();
  expect(await viewport(page)).toEqual(moved);
  await page.getByTitle("Zoom out", { exact: true }).click();
  await expect
    .poll(async () => (await viewport(page)).zoom)
    .toBeLessThan(moved.zoom);
  await page.getByTitle("Fit map", { exact: true }).click();
  await expect.poll(() => viewport(page)).toEqual(start);
  await graph(page);
  await card(page, "db").press("Enter");
  await button(page, "Open resource details").click();
  await detail(page, "db");
});

for (const mode of ["online", "offline", "offline-reload"]) {
  base(
    "health transitions without stopping the process - " + mode,
    async ({ context }) => {
      let code = 200;
      const probe = createServer((_, response) => {
        response.writeHead(code);
        response.end();
      });
      await new Promise((resolve, reject) =>
        probe.once("error", reject).listen(0, "127.0.0.1", resolve),
      );
      try {
        const config = workspace.replace(
          "name: Database",
          "name: Database\n    healthcheck: {http: {url: 'http://127.0.0.1:" +
            probe.address().port +
            "/health'}}",
        );
        await withStack(config, ["db"], async ({ address, cwd }) => {
          const tab = await openTab(context, address);
          const { page } = tab;
          await map(page);
          await select(page, "east");
          await status(page, "db", "Healthy");
          const states = ["Healthy", "Health check failed", "Healthy"];
          for (const i of [1, 2]) {
            if (mode !== "online") await tab.interrupt();
            code = i === 1 ? 503 : 200;
            if (mode !== "online") {
              await status(page, "db", states[i - 1]);
              if (mode === "offline-reload") await tab.reload();
              await tab.reconnect();
            }
            // A connected map should update on the periodic server snapshot.
            await expect(card(page, "db").locator(".badge")).toHaveText(
              states[i],
              { timeout: 12000 },
            );
            await graph(page, "east");
          }
          expect(readPids(join(cwd, "db.pids"))).toHaveLength(1);
        });
      } finally {
        probe.close();
      }
    },
  );
}

for (const id of all) {
  test(
    "navigate offline and reconnect in the detail page - " + id,
    async ({ stack }) => {
      const tab = await stack.open();
      const { page } = tab;
      const env = east.includes(id) ? "east" : "west";
      await map(page);
      await select(page, env);
      await tab.interrupt();
      await card(page, id).click();
      await button(page, "Open resource details").click();
      await detail(page, id);
      await expect(page.locator(".detailPage .profileTrigger")).toBeDisabled();
      await tab.reconnect();
      await expect(page.locator(".detailPage .profileTrigger")).toBeEnabled();
      await button(page, "Back to map").click();
      await graph(page, env);
    },
  );
}

test("unknown deep link returns to the map", async ({ stack }) => {
  const { page } = await stack.open();
  await page.goto(new URL("/?view=map&resource=missing", page.url()).href);
  await expect(page.getByText("Resource not found")).toBeVisible();
  await button(page, "Go back").click();
  await graph(page);
});

test("start and stop a dependency chain from a map detail and observe the nodes", async ({
  stack,
}) => {
  const [a, b] = await Promise.all([stack.open(), stack.open()]);
  await Promise.all([map(a.page), map(b.page)]);
  await select(a.page, "west");
  await graph(b.page);
  await card(a.page, "web").click();
  await button(a.page, "Open resource details").click();
  await detail(a.page, "web");
  await button(a.page, "Start Website").click();
  await expect(dialog(a.page)).toContainText("Backend");
  await button(dialog(a.page), "Start with dependencies").click();
  await finish(a.page);
  for (const id of ["web", "api", "db"]) await status(b.page, id, "Running");
  await status(b.page, "solo", "Stopped");
  await changeState(a.page, "Stop", "web");
  await status(b.page, "web", "Stopped");
  await status(b.page, "api", "Running");
  await button(a.page, "Back to map").click();
  await graph(a.page, "west");
  await status(a.page, "web", "Stopped");
  expect(stack.pids("db")).toHaveLength(1);
});

test("@golden inspect both directions and manage a resource without leaving the map", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await map(page);
  await card(page, "api").click();
  await card(page, "jobs").hover();
  await expect(canvas(page).locator(".mapIncoming")).toHaveCount(1);
  await expect(canvas(page).locator(".mapOutgoing")).toHaveCount(1);
  await changeState(page, "Start", "api");
  await status(page, "api", "Running");
  await changeState(page, "Stop", "api");
  await status(page, "api", "Stopped");
  await button(page, "Close").click();
  await expect(page.locator(".mapInspector")).toHaveCount(0);
  await card(page, "api").click();
  await button(page, "Open resource details").click();
  const settings = page.locator(
    ".launchPanel > details.launchSettings:last-child",
  );
  await expect(settings.locator("dl")).toBeHidden();
  await settings.locator("summary").click();
  await expect(settings.locator("dl")).toBeVisible();
  await expect(settings).toContainText("src/api");
  await expect(page.locator(".launchSettings")).toContainText("SIGTERM");
});

for (const width of [532, 680, 681, 1280]) {
  test(
    "inspector floats inside the map at width " + width,
    async ({ stack }) => {
      const { page } = await stack.open();
      await page.setViewportSize({ width, height: 764 });
      const sections = page.getByRole("combobox", { name: "Sections" });
      if (await sections.isVisible()) await sections.selectOption("map");
      else await map(page);
      await graph(page);
      const bounds = () =>
        canvas(page).evaluate((e) => [e.offsetWidth, e.offsetHeight]);
      const before = await bounds();
      await card(page, "api").click();
      const panel = page.locator(".mapInspector");
      await expect(panel).toBeVisible();
      const actions = panel.locator(".buttons");
      await expect(actions.locator("button.logs")).toBeVisible();
      await expect(actions).toHaveText("");
      expect(await bounds()).toEqual(before);
      const box = await panel.boundingBox(),
        frame = await canvas(page).boundingBox();
      expect(frame.y + frame.height).toBeLessThanOrEqual(764);
      const right = frame.x + frame.width - box.x - box.width;
      if (width <= 680) {
        expect(right).toBeCloseTo(12, 0);
        expect(box.x - frame.x).toBeCloseTo(12, 0);
        expect(frame.y + frame.height - box.y - box.height).toBeCloseTo(12, 0);
      } else {
        expect(right).toBeCloseTo(16, 0);
        expect(box.y - frame.y).toBeCloseTo(16, 0);
      }
      await page.keyboard.press("Escape");
      await expect(panel).toHaveCount(0);
    },
  );
}

for (const width of [390, 652, 1280]) {
  base("search 30 environments on the map at " + width, async ({ page }) => {
    await withStack(manyEnvironments, null, async ({ address }) => {
      await page.setViewportSize({ width, height: 854 });
      const url = new URL(address);
      url.searchParams.set("view", "map");
      await page.goto(url.href);
      const search = page.getByRole("combobox", {
        name: "Search by environment name or ID",
      });
      const options = page.locator(".navbody [role=option]");
      const nodes = canvas(page).locator(".mapCard");
      await expect(nodes).toHaveCount(2);
      await openEnvironment(page);
      await expect(search).toBeFocused();
      await expect(options).toHaveCount(31);
      const menu = await page.locator(".navbody .pickerMenu").boundingBox();
      expect(menu.x).toBeGreaterThanOrEqual(0);
      expect(menu.x + menu.width).toBeLessThanOrEqual(width);
      await search.fill("  gION 27 ");
      await expect(options).toHaveCount(1);
      await options.click();
      await expect(nodes).toHaveCount(1);
      await expect(card(page, "web")).toBeVisible();
      await openEnvironment(page);
      await expect(search).toHaveValue("");
      await search.fill("missing");
      await expect(page.getByText("No matches", { exact: true })).toBeVisible();
      await search.press("Escape");
      await expect(scope(page)).toHaveJSProperty("value", "zone-27");
      await openEnvironment(page);
      await search.fill("Region 29");
      await expect(options).toHaveCount(2);
      await search.fill("ZONE-29");
      await expect(options).toHaveCount(1);
      await search.press("Enter");
      await expect(nodes).toHaveCount(1);
      await expect(card(page, "api")).toBeVisible();
      await page.reload();
      await expect(scope(page)).toHaveJSProperty("value", "zone-29");
      await expect(card(page, "api")).toBeVisible();
      await chooseEnvironment(page, "");
      await expect(nodes).toHaveCount(2);
      await expect(scope(page)).toHaveText("All environments");
      await expect(profile(page)).toHaveJSProperty("value", "test");
    });
  });
}

for (const width of [532, 1280]) {
  test(
    "map intersects group, tag and environment at " + width,
    async ({ stack }) => {
      const { page } = await stack.open();
      await map(page);
      await page.setViewportSize({ width, height: 764 });
      const reset = button(page, "Reset filters");
      await expect(reset).toBeVisible();
      await expect(reset).toBeDisabled();
      const canvas = page.locator(".mapCanvas");
      await expect(canvas).toBeVisible();
      const initial = await canvas.boundingBox();
      if (width === 532) await button(page, "Filters").click();
      const nav = page.locator("nav");
      await nav.getByRole("button", { name: "Core 3" }).click();
      await graph(page, "", ["api", "db", "web"]);
      await nav.locator("summary").filter({ hasText: "Services" }).click();
      await nav.getByRole("button", { name: "Backend tag 3" }).click();
      await graph(page, "", ["api", "db"]);
      await chooseEnvironment(page, "west");
      await graph(page, "west", []);
      await expect(reset).toBeEnabled();
      expect(await canvas.boundingBox()).toEqual(initial);
      await page.reload();
      await graph(page, "west", []);
      await page
        .locator(".activeTags")
        .getByText("Backend tag", { exact: true })
        .click();
      await graph(page, "west", ["web"]);
      await reset.click();
      await graph(page);
      await expect(reset).toBeDisabled();
      expect(await canvas.boundingBox()).toEqual(initial);
      expect(
        await page.evaluate(
          () => globalThis.document.documentElement.scrollWidth,
        ),
      ).toBeLessThanOrEqual(width);
    },
  );
}

test("list and map share only common filters across navigation, reset and reload", async ({
  stack,
}) => {
  const { page } = await stack.open();
  const search = page.getByRole("searchbox", { name: "Find resource" });
  const running = page
    .locator(".filters button")
    .filter({ hasText: "Running" });
  const nav = page.locator("nav");
  await search.fill("Database");
  await running.click();
  await nav.getByRole("button", { name: "Core 3" }).click();
  await nav.locator("summary").filter({ hasText: "Services" }).click();
  await nav.getByRole("button", { name: "Backend tag 3" }).click();
  await chooseEnvironment(page, "east");
  await map(page);
  await graph(page, "east", ["api", "db"]);
  const deepLink = new URL(page.url());
  expect(deepLink.searchParams.getAll("pick")).toEqual([
    "group:core",
    "app:backend",
  ]);
  expect(deepLink.searchParams.get("scope")).toBe("east");
  expect(deepLink.searchParams.get("q")).toBe("Database");
  expect(deepLink.searchParams.get("status")).toBe("Running");
  await page
    .locator(".activeTags")
    .getByText("Backend tag", { exact: true })
    .click();
  await chooseEnvironment(page, "west");
  await graph(page, "west", ["web"]);
  await button(page, "Resources").click();
  await expect(search).toHaveValue("Database");
  await expect(running).toHaveAttribute("aria-pressed", "true");
  await expect(scope(page)).toHaveJSProperty("value", "west");
  await expect(nav.getByRole("button", { name: "Core 3" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(page.locator("[data-resource]")).toHaveCount(0);
  await map(page);
  await page.reload();
  await graph(page, "west", ["web"]);
  await button(page, "Reset filters").click();
  await graph(page);
  await expect(button(page, "Reset filters")).toBeDisabled();
  await button(page, "Resources").click();
  await page.reload();
  await expect(search).toHaveValue("Database");
  await expect(running).toHaveAttribute("aria-pressed", "true");
  await expect(scope(page)).toHaveJSProperty("value", "");
  await expect(page.locator("[data-resource]")).toHaveCount(1);
});
