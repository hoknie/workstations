import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test as base } from "playwright/test";

import { close, save, target } from "./binding-stack.mjs";
import { chooseProfile } from "./stack.mjs";
import { openTab, withStack } from "./stack.mjs";

const policy = "public: [DISPLAY, EMPTY, STAGE, LABEL, PIN]\n  private: [PIN]";
const workspace = (visibility = policy) => `
version: 1
name: Detail tests
default_profile: test
scopes:
  default: east
  registry:
    east: {type: local, name: East, read_only: false}
    west: {type: local, name: West, read_only: false}
env:
  ${visibility}
  vars: {DISPLAY: 'Demo space', EMPTY: '', PIN: 'sample-pin'}
profiles:
  test: {scope: east, env: {vars: {STAGE: sandbox, CODE: blue-marker}}}
  alternate: {scope: west, env: {vars: {STAGE: alternate, CODE: green-marker}}}
services:
  web:
    name: Website
    dependencies: [api, i:db]
    control: {local: {read_only: false, run: 'exec sleep 120', env: {vars: {LABEL: frontend, TOKEN: web-marker}}}}
  api:
    name: Backend
    description: Test service
    dependencies: [i:db]
    tags: [backend]
    endpoints: {http: {url: 'http://127.0.0.1:16401/health'}}
    urls: https://example.invalid/manual
    control:
      default: local
      local: {read_only: false, run: 'exec sleep 120', env: {vars: {LABEL: backend, TOKEN: api-marker}}}
      command: 'true'
  solo:
    name: Standalone
    control: {local: {read_only: false, run: 'exec sleep 120'}}
infrastructure:
  db:
    name: Database
    control: {local: {read_only: false, run: 'exec sleep 120', env: {vars: {LABEL: storage, TOKEN: db-marker}}}}
`;

const titles = {
  web: "Website",
  api: "Backend",
  "i:db": "Database",
  solo: "Standalone",
};
const dependencies = {
  web: ["api", "i:db"],
  api: ["i:db"],
  "i:db": [],
  solo: [],
};
const button = (page, name) => page.getByRole("button", { name, exact: true });
const variables = (page) => page.locator(".launchVariables");
const summary = (page) => variables(page).locator("summary");
const row = (page, key) =>
  variables(page)
    .locator("dl > div")
    .filter({ has: page.locator("dt code").getByText(key, { exact: true }) });
const search = (page) => variables(page).getByRole("searchbox");
const profile = (page) => page.locator(".facts .profileTrigger");
const link = (page, id) => page.locator('.relatedResource[title="' + id + '"]');
const follow = (page, id) => link(page, id).click();
const delayedValue = (event) =>
  event.type === "result" && typeof event.data?.value === "string";
const delayedList = (event) =>
  event.type === "result" && Boolean(event.data?.values);
const test = base.extend({
  stack: async ({ context }, use) =>
    withStack(workspace(), ["i:db"], async ({ address, ws }) => {
      await use({
        open: async (id = "api") => {
          const frames = [];
          const tab = await openTab(context, address, "test", (event) =>
            frames.push(event),
          );
          if (id) await button(tab.page, "Details - " + id).click();
          return { ...tab, frames };
        },
        ws,
      });
    }),
});

test("resource links stay open across the hover gap and support keyboard navigation", async ({
  stack,
}) => {
  const { page } = await stack.open(null);
  await page.setViewportSize({ width: 794, height: 854 });
  const trigger = page
    .locator(".row")
    .filter({ hasText: "Website" })
    .locator(".deps");
  const popup = page.getByRole("dialog", { name: "Dependencies - 2" });
  await trigger.hover();
  const database = popup.getByRole("button", { name: /Database/ });
  await database.hover();
  await expect(database).toBeVisible();
  await database.click();
  await detail(page, "i:db");
  await page.goBack();
  await trigger.focus();
  await trigger.press("Enter");
  const backend = popup.getByRole("button", { name: /Backend/ });
  await expect(backend).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(popup).toHaveCount(0);
  await expect(trigger).toBeFocused();
  await trigger.press("ArrowDown");
  await expect(backend).toBeFocused();
  await page.keyboard.press("Enter");
  await detail(page, "api");
});

async function panel(page) {
  await summary(page).click();
  await expect(button(page, "Show PIN")).toBeVisible();
}
async function reveal(page, key = "PIN", value = "sample-pin") {
  await button(page, "Show " + key).click();
  await expect(row(page, key).locator("dd code")).toHaveText(value);
  await expect(button(page, "Hide " + key)).toBeVisible();
}
async function masked(page, key = "PIN") {
  await expect(row(page, key).getByLabel("Hidden")).toBeVisible();
  await expect(row(page, key).locator("dd code, .copyValue")).toHaveCount(0);
  await expect(button(page, "Show " + key)).toBeVisible();
}
async function collapsed(page) {
  await expect(variables(page)).toHaveJSProperty("open", false);
  await expect(variables(page)).not.toContainText(/marker|sample-pin/);
  await expect(
    variables(page).locator('button[aria-label^="Hide "]'),
  ).toHaveCount(0);
}

async function detail(page, id) {
  await expect(page).toHaveURL(
    (url) => url.searchParams.get("resource") === id,
  );
  await expect(page.locator(".identityTop h1")).toHaveText(titles[id]);
  await expect(page.locator(".identityTop small")).toContainText(" - " + id);
  const reverse = Object.keys(dependencies).filter((key) =>
    dependencies[key].includes(id),
  );
  for (const [label, ids] of [
    ["Dependencies", dependencies[id]],
    ["Used by", reverse],
  ]) {
    const section = page.locator(".pageGrid section").filter({
      has: page.getByRole("heading", {
        name: label + " (" + ids.length + ")",
        exact: true,
      }),
    });
    await expect(section.locator(".relatedResource")).toHaveCount(ids.length);
    if (!ids.length) await expect(section).toContainText("None");
    for (const name of ids)
      await expect(section.locator('[title="' + name + '"]')).toContainText(
        titles[name],
      );
  }
}

test("identity, tags, endpoints, controls and variable sources", async ({
  stack,
}) => {
  const { page, frames } = await stack.open();
  await detail(page, "api");
  await expect(page.locator(".identity")).toContainText("Test service");
  await button(page, "Logs command - Backend").click();
  await expect(page.getByRole("dialog")).toContainText("ws logs --follow");
  await page.keyboard.press("Escape");
  await expect(page.locator(".identity .terminalCommand")).toHaveCount(1);
  await expect(page.locator(".facts dd")).toHaveText([
    /East/,
    /Process/,
    /test/,
  ]);
  await expect(profile(page)).toHaveJSProperty("value", "test");
  await expect(page.locator(".endpoint a")).toHaveText([
    "http://127.0.0.1:16401/health",
    "https://example.invalid/manual",
  ]);
  await expect(link(page, "i:db")).toContainText("Running");
  await expect(link(page, "web")).toContainText("Stopped");
  await collapsed(page);
  expect(frames.some(delayedList)).toBe(false);
  await panel(page);
  await expect(summary(page)).toContainText("(7)");
  for (const [key, source, value] of [
    ["DISPLAY", "Workspace", "Demo space"],
    ["EMPTY", "Workspace", '""'],
    ["LABEL", "Control", "backend"],
    ["STAGE", "Profile", "sandbox"],
    ["CODE", "Profile"],
    ["TOKEN", "Control"],
    ["PIN", "Workspace"],
  ]) {
    await expect(row(page, key).locator("dt small")).toHaveText(source);
    if (value)
      await expect(row(page, key).locator("dd code")).toHaveText(value);
    else await masked(page, key);
  }
  expect(frames.filter(delayedList)).toHaveLength(1);
  expect(JSON.stringify(frames)).not.toMatch(
    /sample-pin|blue-marker|api-marker/,
  );
  await page.locator(".identity .tags button").click();
  await expect(page.locator(".row .resourceMeta")).toHaveCount(1);
  await expect(button(page, "Details - api")).toBeVisible();
});

for (const id of Object.keys(titles)) {
  for (const route of ["list", "direct", "reload", "mobile"]) {
    test(`${route} detail and back - ${id}`, async ({ stack }) => {
      const { page } = await stack.open(null);
      if (route === "mobile")
        await page.setViewportSize({ width: 390, height: 844 });
      if (route === "direct")
        await page.goto(
          new URL("/?resource=" + encodeURIComponent(id), page.url()).href,
        );
      else await button(page, "Details - " + id).press("Enter");
      await detail(page, id);
      await panel(page);
      await reveal(page);
      if (route === "reload") {
        await page.reload();
        await detail(page, id);
        await collapsed(page);
      }
      await button(page, "Back to resources").click();
      await expect(page.locator(".row .resourceMeta")).toHaveCount(4);
      if (route === "direct") await page.goBack();
      else await page.goForward();
      await detail(page, id);
      await collapsed(page);
      await panel(page);
      await masked(page);
    });
  }
}

for (const [from, ids] of Object.entries(dependencies)) {
  for (const dep of ids) {
    for (const [start, end] of [
      [from, dep],
      [dep, from],
    ]) {
      for (const mode of ["online", "offline", "offline reload", "history"]) {
        test(`related ${start} to ${end} - ${mode}`, async ({ stack }) => {
          const tab = await stack.open(start);
          const { page } = tab;
          await panel(page);
          await reveal(page, "TOKEN", start.replace("i:", "") + "-marker");
          const offline = mode.startsWith("offline");
          if (offline) await tab.interrupt();
          await follow(page, end);
          await detail(page, end);
          await collapsed(page);
          if (offline) {
            await summary(page).click();
            await expect(
              variables(page).locator('button[aria-label^="Show "]'),
            ).toHaveCount(0);
            await expect(button(page, "Copy .env")).toBeDisabled();
            if (mode === "offline reload") await tab.reload();
            await tab.restore(mode === "offline reload");
            await detail(page, end);
            await collapsed(page);
          }
          if (mode === "history") {
            await page.goBack();
            await detail(page, start);
            await collapsed(page);
            await page.goForward();
            await detail(page, end);
          }
          await panel(page);
          await masked(page, "TOKEN");
          await reveal(page, "TOKEN", end.replace("i:", "") + "-marker");
          await button(page, "Back to resources").click();
          await expect(
            page.getByRole("searchbox", { name: "Find resource" }),
          ).toBeVisible();
        });
      }
    }
  }
}

test("unknown direct resource offers a route back to the list", async ({
  stack,
}) => {
  const { page } = await stack.open(null);
  await page.goto(new URL("/?resource=missing", page.url()).href);
  await expect(page.locator("main.empty")).toContainText("Resource not found");
  await button(page, "Go back").click();
  await expect(button(page, "Details - api")).toBeVisible();
});

for (const [label, visibility, visible] of [
  ["implicit", "", "CODE DISPLAY EMPTY LABEL PIN STAGE TOKEN"],
  ["private only", "private: [TOKEN, PIN]", "CODE DISPLAY EMPTY LABEL STAGE"],
  ["empty allowlist", "public: []", ""],
  ["allowlist", "public: [DISPLAY, TOKEN]", "DISPLAY TOKEN"],
  ["private wins", policy, "DISPLAY EMPTY LABEL STAGE"],
]) {
  base("launch visibility - " + label, async ({ context }) => {
    await withStack(workspace(visibility), null, async ({ address }) => {
      const { page } = await openTab(context, address);
      await button(page, "Details - api").click();
      await summary(page).click();
      await expect(variables(page).getByText("Loading...")).toHaveCount(0);
      const names = visible.split(" ").filter(Boolean);
      await expect(variables(page).locator("dd code")).toHaveCount(
        names.length,
      );
      await expect(
        variables(page).locator('button[aria-label^="Show "]'),
      ).toHaveCount(7 - names.length);
      for (const name of names)
        await expect(row(page, name).locator("dd code")).toBeVisible();
      if (!names.length) await expect(button(page, "Copy .env")).toBeDisabled();
    });
  });
}

test("search only sees visible values and never exports temporarily revealed keys", async ({
  stack,
}) => {
  const { page } = await stack.open();
  // Compare writes inside the tab without touching the host clipboard.
  await page.evaluate(() => {
    Object.defineProperty(globalThis.navigator, "clipboard", {
      value: {
        writeText: async (value) => {
          globalThis.lastWrite = value;
        },
      },
    });
  });
  const copied = async (name, expected) => {
    await button(page, name).click();
    await expect
      .poll(() =>
        page.evaluate((value) => globalThis.lastWrite === value, expected),
      )
      .toBe(true);
  };
  await panel(page);
  await copied(
    "Copy .env",
    'DISPLAY="Demo space"\nEMPTY=\nLABEL=backend\nSTAGE=sandbox',
  );
  await search(page).fill("  BaCkEnd ");
  await expect(variables(page).getByRole("status")).toHaveText("1 of 7");
  await copied("Copy .env", "LABEL=backend");
  await search(page).fill("api-marker");
  await expect(variables(page)).toContainText("No matches");
  await expect(button(page, "Copy .env")).toBeDisabled();
  await search(page).fill("token");
  await masked(page, "TOKEN");
  await reveal(page, "TOKEN", "api-marker");
  await copied("Copy TOKEN", "api-marker");
  await search(page).fill("api-marker");
  await expect(row(page, "TOKEN")).toBeVisible();
  await expect(button(page, "Copy .env")).toBeDisabled();
  await search(page).clear();
  await copied(
    "Copy .env",
    'DISPLAY="Demo space"\nEMPTY=\nLABEL=backend\nSTAGE=sandbox',
  );
  await search(page).fill("api-marker");
  await button(page, "Hide TOKEN").click();
  await expect(variables(page)).toContainText("No matches");
  await summary(page).click();
  await panel(page);
  await expect(search(page)).toHaveValue("");
  await masked(page, "TOKEN");
  await copied("Copy EMPTY", "");
});

test("clipboard rejection leaves masked values hidden and allows retry", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await page.evaluate(() => {
    let deny = true;
    Object.defineProperty(globalThis.navigator, "clipboard", {
      value: {
        writeText: async () => {
          if (deny) {
            deny = false;
            throw new Error("denied");
          }
        },
      },
    });
  });
  await panel(page);
  await button(page, "Copy .env").click();
  await expect(variables(page).getByRole("alert")).toHaveText("Copy failed");
  await masked(page);
  await button(page, "Copy .env").click();
  await expect(button(page, "Copied")).toBeVisible();
  await expect(variables(page).getByRole("alert")).toHaveCount(0);
});

test("the 30 second window starts on reply and a new reveal replaces the old timer", async ({
  stack,
}) => {
  const tab = await stack.open();
  const { page } = tab;
  await page.clock.install();
  await panel(page);
  const pending = tab.holdNext(delayedValue);
  await button(page, "Show PIN").click();
  const release = await pending;
  await page.clock.fastForward(31000);
  await expect(row(page, "PIN")).toContainText("Loading...");
  release();
  await expect(row(page, "PIN").locator("dd code")).toHaveText("sample-pin");
  await page.clock.fastForward(20000);
  await reveal(page, "TOKEN", "api-marker");
  await masked(page);
  await page.clock.fastForward(11000);
  await expect(row(page, "TOKEN").locator("dd code")).toHaveText("api-marker");
  await page.clock.fastForward(19000);
  await masked(page, "TOKEN");
});

test("@golden a reveal is a single private reply and never enters persisted dashboard data", async ({
  stack,
}) => {
  const [tab, other] = await Promise.all([stack.open(), stack.open()]);
  const { page, frames } = tab;
  await Promise.all([panel(page), panel(other.page)]);
  await reveal(page, "TOKEN", "api-marker");
  await masked(other.page, "TOKEN");
  await button(page, "Refresh").click();
  await expect(button(page, "Refresh")).toBeEnabled();
  const replies = frames.filter(delayedValue);
  expect(replies.map((event) => event.data)).toEqual([{ value: "api-marker" }]);
  expect(
    JSON.stringify([
      ...frames.filter((event) => !delayedValue(event)),
      ...other.frames,
    ]),
  ).not.toContain("api-marker");
  const saved = await page.evaluate(() =>
    JSON.stringify([
      globalThis.history.state,
      globalThis.location.href,
      globalThis.localStorage,
      globalThis.sessionStorage,
    ]),
  );
  expect(saved).not.toContain("api-marker");
  expect(stack.ws("status", "--json")).not.toContain("api-marker");
  await button(page, "Hide TOKEN").click();
  await masked(page, "TOKEN");
  await page.close();
  const next = await stack.open();
  await panel(next.page);
  await masked(next.page, "TOKEN");
  expect(next.frames.some(delayedValue)).toBe(false);
});

async function deliver(page, release) {
  release();
  await page.evaluate(
    () =>
      new Promise((resolve) =>
        globalThis.requestAnimationFrame(() =>
          globalThis.requestAnimationFrame(() => resolve()),
        ),
      ),
  );
}

async function switchProfile(page, id) {
  await chooseProfile(page, id);
  await button(page, "Without restart").click();
  await expect(profile(page)).toHaveJSProperty("value", id);
}
for (const stage of ["list", "pending reveal", "revealed"]) {
  for (const exit of [
    "collapse",
    "dependency",
    "profile",
    "binding",
    "disconnect",
    "offline reload",
    "reload",
  ]) {
    test(`discard ${stage} on ${exit}`, async ({ stack }) => {
      const tab = await stack.open();
      const { page, frames } = tab;
      const pending =
        stage === "revealed"
          ? null
          : tab.holdNext(stage === "list" ? delayedList : delayedValue);
      if (stage === "list") await summary(page).click();
      else {
        await panel(page);
        if (stage === "pending reveal") await button(page, "Show CODE").click();
        else await reveal(page, "CODE", "blue-marker");
      }
      const release = await pending;
      if (release) await expect(variables(page)).toContainText("Loading...");
      if (exit === "collapse") await summary(page).click();
      if (exit === "dependency") await follow(page, "i:db");
      if (exit === "profile") await switchProfile(page, "alternate");
      if (exit === "binding") {
        const { page: editor } = await stack.open(null);
        await target(editor, "api").click();
        await save(editor, { scope: "west" });
        await close(editor);
        await expect(page.locator(".facts .environmentButton")).toContainText(
          "West",
        );
      }
      if (exit === "disconnect" || exit === "offline reload") {
        await tab.interrupt();
        await collapsed(page);
        if (exit === "offline reload") await tab.reload();
        await tab.restore(exit === "offline reload");
      }
      if (exit === "reload") await page.reload();
      await detail(page, exit === "dependency" ? "i:db" : "api");
      await collapsed(page);
      await panel(page);
      if (
        release &&
        ["collapse", "dependency", "profile", "binding"].includes(exit)
      ) {
        await deliver(page, release);
      }
      await masked(page, "CODE");
      await expect(row(page, "STAGE").locator("dd code")).toHaveText(
        exit === "profile" ? "alternate" : "sandbox",
      );
      await expect(row(page, "LABEL").locator("dd code")).toHaveText(
        exit === "dependency" ? "storage" : "backend",
      );
      expect(
        frames.filter((event) => event.data?.value === "blue-marker"),
      ).toHaveLength(stage === "list" ? 0 : 1);
      await reveal(
        page,
        "CODE",
        exit === "profile" ? "green-marker" : "blue-marker",
      );
    });
  }
}

for (const action of ["hide", "replace"]) {
  test("ignore an older reveal after " + action, async ({ stack }) => {
    const tab = await stack.open();
    const { page } = tab;
    await panel(page);
    const pending = tab.holdNext(delayedValue);
    await button(page, "Show PIN").click();
    const release = await pending;
    await expect(row(page, "PIN")).toContainText("Loading...");
    if (action === "hide") await button(page, "Hide PIN").click();
    else await reveal(page, "TOKEN", "api-marker");
    await deliver(page, release);
    await masked(page);
    if (action === "replace")
      await expect(row(page, "TOKEN").locator("dd code")).toHaveText(
        "api-marker",
      );
  });
}

for (const same of [true, false]) {
  for (const [outage, offline] of [
    "online",
    "first",
    "second",
    "both",
  ].entries()) {
    for (const [reload, label] of [
      "neither",
      "first",
      "second",
      "both",
    ].entries()) {
      test(`independent secrets - ${same ? "same" : "different"} resource - offline ${offline} - reload ${label}`, async ({
        stack,
      }) => {
        const ids = ["api", same ? "api" : "i:db"];
        const tabs = await Promise.all(ids.map((id) => stack.open(id)));
        const each = (fn) => Promise.all(tabs.map(fn));
        const loads = [0, 0];
        const keys = ["TOKEN", "CODE"];
        const markers = ["api-marker", "blue-marker"];
        await each(async ({ page }, i) => {
          page.on("load", () => loads[i]++);
          await panel(page);
          await reveal(page, keys[i], markers[i]);
          await masked(page, keys[1 - i]);
          await search(page).fill(keys[i]);
        });
        await each((tab, i) =>
          outage & (1 << i) ? tab.interrupt() : undefined,
        );
        await each(async (tab, i) => {
          if (reload & (1 << i)) {
            if (outage & (1 << i)) await tab.reload();
            else await tab.page.reload();
          }
        });
        await each(async (tab, i) => {
          const { page } = tab;
          if (outage & (1 << i)) await tab.restore(Boolean(reload & (1 << i)));
          await detail(page, ids[i]);
          if ((reload | outage) & (1 << i)) {
            await collapsed(page);
            await panel(page);
            await expect(search(page)).toHaveValue("");
            await masked(page, keys[i]);
          } else {
            await expect(search(page)).toHaveValue(keys[i]);
            await expect(row(page, keys[i]).locator("dd code")).toHaveText(
              markers[i],
            );
            await search(page).clear();
            await button(page, "Hide " + keys[i]).click();
          }
          await masked(page, keys[1 - i]);
          expect(
            tab.frames.filter(delayedValue).map((e) => e.data.value),
          ).toEqual([markers[i]]);
          await reveal(page, keys[i], markers[i]);
        });
        expect(loads).toEqual([reload & 1, reload >> 1]);
      });
    }
  }
}

test("control override and reset clear only the affected resource", async ({
  stack,
}) => {
  const [{ page }, { page: editor }, { page: other }] = await Promise.all([
    stack.open(),
    stack.open(null),
    stack.open("web"),
  ]);
  for (const current of [page, other]) {
    await panel(current);
    await reveal(current);
  }
  for (const binding of [{ control: "command" }, null]) {
    await target(editor, "api").click();
    await save(editor, binding);
    await close(editor);
    await expect(page.locator(".facts dd").nth(1)).toContainText(
      binding ? "Command" : "Process",
    );
    await collapsed(page);
    await panel(page);
    await masked(page);
    await expect(row(page, "TOKEN")).toHaveCount(binding ? 0 : 1);
    await expect(row(other, "PIN").locator("dd code")).toHaveText("sample-pin");
    await reveal(page);
  }
});

test("shared dependency updates its badge across two disconnects without restoring secrets", async ({
  stack,
}) => {
  const tab = await stack.open();
  const { page } = tab;
  for (const [action, status] of [
    ["stop", "Stopped"],
    ["up", "Running"],
  ]) {
    await panel(page);
    await reveal(page);
    await tab.interrupt();
    stack.ws(action, "i:db");
    await tab.reconnect();
    await expect(profile(page)).toBeEnabled();
    await expect(link(page, "i:db")).toContainText(status);
    await collapsed(page);
  }
  await follow(page, "i:db");
  await expect(page.locator(".identityTop")).toContainText("Running");
});

test("multi-hop history preserves the filtered list and never restores a reveal", async ({
  stack,
}) => {
  const { page } = await stack.open(null);
  const filter = page.getByRole("searchbox", { name: "Find resource" });
  await filter.fill("Website");
  await button(page, "Details - web").click();
  for (const id of ["api", "i:db", "api", "web"]) {
    await panel(page);
    await reveal(page);
    await follow(page, id);
    await detail(page, id);
    await collapsed(page);
  }
  await page.reload();
  await button(page, "Back to resources").click();
  await expect(filter).toHaveValue("Website");
  await expect(page.locator(".row .resourceMeta")).toHaveCount(1);
  await page.goForward();
  await detail(page, "web");
  await collapsed(page);
});

base(
  "resources without launch metadata omit the variable panel",
  async ({ context }) => {
    await withStack(
      `
version: 1
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  worker: {control: {local: {read_only: false, run: 'exec sleep 120'}}}
`,
      null,
      async ({ address }) => {
        const { page } = await openTab(context, address, "");
        await button(page, "Details - worker").click();
        await expect(page.locator(".detailPage h1")).toBeVisible();
        await expect(variables(page)).toHaveCount(0);
      },
    );
  },
);

for (const stage of ["load", "reveal"]) {
  base(
    "failed variable " + stage + " recovers after the environment is repaired",
    async ({ context }) => {
      const config = workspace().replace(
        "vars: {LABEL: backend",
        "inherit: [DETAIL_SAMPLE], vars: {LABEL: backend",
      );
      await withStack(config, null, async ({ address, cwd }) => {
        const update = (value) => writeFileSync(join(cwd, ".env"), value);
        update("DETAIL_SAMPLE=first-marker\nSUBSTITUTION_ONLY=unused\n");
        const { page } = await openTab(context, address);
        await button(page, "Details - api").click();
        if (stage === "reveal") {
          await panel(page);
          await masked(page, "DETAIL_SAMPLE");
        }
        try {
          update("=invalid\n");
          if (stage === "load") await summary(page).click();
          else await button(page, "Show DETAIL_SAMPLE").click();
          await expect(variables(page).getByRole("alert")).toHaveText(
            "Could not load launch variables.",
          );
          await expect(variables(page)).not.toContainText("first-marker");
        } finally {
          update("DETAIL_SAMPLE=second-marker\nSUBSTITUTION_ONLY=unused\n");
        }
        if (stage === "load") {
          await summary(page).click();
          await panel(page);
        }
        await expect(row(page, "DETAIL_SAMPLE").locator("dt small")).toHaveText(
          "Inherited",
        );
        await expect(row(page, "SUBSTITUTION_ONLY")).toHaveCount(0);
        await reveal(page, "DETAIL_SAMPLE", "second-marker");
        await expect(variables(page).getByRole("alert")).toHaveCount(0);
      });
    },
  );
}

test("manual address copy stays on the page when clipboard access fails", async ({
  page,
}) => {
  const config = workspace().replace(
    "http://127.0.0.1:16401/health",
    "tcp://127.0.0.1:16401",
  );
  await withStack(config, null, async ({ address }) => {
    await page.addInitScript(() =>
      Object.defineProperty(navigator, "clipboard", { value: undefined }),
    );
    await page.goto(address);
    await button(page, "Details - api").click();
    await button(page, "Copy http").click();
    const field = page.getByRole("textbox", { name: "Copy the address" });
    await expect(field).toHaveValue("tcp://127.0.0.1:16401");
    await expect(field).toBeFocused();
    expect(
      await field.evaluate(
        (input) => input.selectionEnd - input.selectionStart,
      ),
    ).toBe("tcp://127.0.0.1:16401".length);
  });
});

base(
  "both relation lists scroll after five rows and keep their headings visible",
  async ({ page }) => {
    const ids = Array.from({ length: 7 }, (_, i) => "dep" + i);
    const config = `
version: 1
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  center:
    dependencies: [${ids.join(", ")}]
    control: {local: {read_only: false, run: 'exec sleep 90'}}
${ids
  .map(
    (id, i) => `  ${id}:
    control: {command: 'true'}
  client${i}:
    dependencies: [center]
    control: {command: 'true'}`,
  )
  .join("\n")}
`;
    await withStack(config, null, async ({ address }) => {
      await page.goto(address);
      await page
        .getByRole("button", { name: "Details - center", exact: true })
        .click();
      for (const width of [652, 1280]) {
        await page.setViewportSize({ width, height: 854 });
        for (const name of ["Dependencies (7)", "Used by (7)"]) {
          const section = page
            .locator(".pageGrid section")
            .filter({ has: page.getByRole("heading", { name, exact: true }) });
          const list = section.locator(".relatedList");
          const rows = list.locator(".relatedResource");
          await expect(rows).toHaveCount(7);
          await expect
            .poll(() =>
              list.evaluate((el) =>
                Math.abs(el.clientHeight - el.firstElementChild.offsetHeight),
              ),
            )
            .toBe(0);
          await section.scrollIntoViewIfNeeded();
          await list.evaluate((el) => {
            el.scrollTop = 0;
          });
          await expect(rows.nth(4)).toBeInViewport({ ratio: 0.99 });
          await expect(rows.nth(5)).not.toBeInViewport();
          await rows.last().scrollIntoViewIfNeeded();
          await expect(rows.last()).toBeInViewport({ ratio: 0.99 });
          await expect(section.locator("h3")).toBeInViewport();
        }
      }
    });
  },
);
