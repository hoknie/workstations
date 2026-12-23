import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test as base } from "playwright/test";

import { openTab, withStack } from "./stack.mjs";

const names = ["alpha", "beta", "guard"];
const actions = ["Start", "Stop", "Restart"];
// A hook barrier lets the test choose exactly when the server can finish.
function hook(action, id) {
  const step = action + "-" + id;
  return `
          before_${action}:
            - command: |
                echo ${step} >> trace
                if [ -f pause-${step} ]; then
                  echo checkpoint-${step}
                  while [ ! -f release ]; do sleep 0.05; done
                  echo released-${step}
                fi
                if [ -f fail-${step} ]; then exit 1; fi`;
}
const workspace = `
version: 1
name: Resource tests
default_profile: test
profiles:
  test: {scope: local}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
${names
  .map(
    (id) => `
  ${id}:
    ${id === "beta" ? "dependencies: [alpha]" : ""}
    control:
      local:
        read_only: false
        run: 'echo $$ >> ${id}.pids && exec sleep 120'
        hooks:${hook("start", id)}${hook("stop", id)}
`,
  )
  .join("")}
`;

const test = base.extend({
  initial: [[], { option: true }],
  stack: async ({ context, initial }, use) =>
    withStack(
      workspace,
      ["guard", ...initial],
      async ({ address, cwd, ws }) => {
        const file = (name) => join(cwd, name);
        const signal = (name) => writeFileSync(file(name), "");
        const read = (name) =>
          readFileSync(file(name), "utf8").trim().split("\n").filter(Boolean);
        const release = () => signal("release");
        writeFileSync(file("trace"), "");
        try {
          await use({
            open: () => openTab(context, address),
            trace: () => read("trace"),
            pids: (id) => read(id + ".pids"),
            status: () =>
              Object.fromEntries(
                JSON.parse(ws("status", "--json")).services.map((s) => [
                  s.name,
                  s.state,
                ]),
              ),
            pause: (step) => signal("pause-" + step),
            fail: (step) => signal("fail-" + step),
            recover: (step) => rmSync(file("fail-" + step)),
            release,
          });
        } finally {
          release();
          for (const id of names)
            for (const action of ["start", "stop"])
              rmSync(file("fail-" + action + "-" + id), { force: true });
        }
      },
    ),
});
const dialog = (page) => page.getByRole("dialog");
const cancel = (page) => dialog(page).locator(".cancelJob");
const choose = (page, id) =>
  page.getByRole("checkbox", { name: "Select " + id, exact: true });
const actionButton = (page, action, target) =>
  page.getByRole("button", { name: action + " " + target, exact: true });
const batch = (page, action, count) =>
  actionButton(page, action, "(" + count + ")");
const phase = (page, status) =>
  expect(dialog(page).locator(".phase")).toHaveText(status);
async function confirmBatch(page, action, targets, accept = true) {
  const prompt = page.waitForEvent("dialog").then(async (d) => {
    const message = d.message();
    if (accept) await d.accept();
    else await d.dismiss();
    expect(message.split("\n").at(-1)).toBe(targets.join(", "));
  });
  await Promise.all([prompt, batch(page, action, targets.length).click()]);
}
async function begin(page, action, targets) {
  if (targets.length === 1)
    return actionButton(page, action, targets[0]).click();
  for (const id of targets) await choose(page, id).check();
  await confirmBatch(page, action, targets);
}
async function progress(page, step, count, action) {
  await expect(dialog(page).locator("progress")).toHaveAttribute(
    "max",
    String(count),
  );
  await expect(
    dialog(page).locator(".logMessage").filter({ hasText: "checkpoint-" }),
  ).toHaveText(["checkpoint-" + step]);
  if (action === "Stop") await expect(cancel(page)).toHaveCount(0);
  else await expect(cancel(page)).toBeEnabled();
}
async function finish(page, status = "Done") {
  await phase(page, status);
  await expect(page.locator(".liveBar")).toHaveCount(0);
  await dialog(page)
    .getByRole("button", { name: "Close", exact: true })
    .click();
}
async function verify(stack, pages, running, trace) {
  const active = ["guard", ...running];
  for (const page of pages) {
    for (const id of names) {
      const on = active.includes(id);
      await expect(actionButton(page, on ? "Stop" : "Start", id)).toBeEnabled();
      await expect(actionButton(page, "Restart", id)).toHaveCount(on ? 1 : 0);
      await expect(
        page.locator(".row").filter({ has: choose(page, id) }),
      ).toContainText(on ? "Running" : "Stopped");
    }
  }
  expect(stack.status()).toEqual(
    Object.fromEntries(
      names.map((id) => [id, active.includes(id) ? "running" : "stopped"]),
    ),
  );
  expect(stack.trace()).toEqual(trace);
  expect(stack.pids("guard")).toHaveLength(1);
}

// "offline" returns during the hook, "late" only after the server finishes.
const disruptions = [
  ["online", "online"],
  ["offline", "online"],
  ["online", "offline"],
  ["offline", "offline"],
  ["reload", "online"],
  ["online", "reload"],
  ["reload", "reload"],
  ["offline-reload", "offline-reload"],
  ["close", "online"],
  ["online", "close"],
  ["close", "close"],
  ["close", "offline"],
  ["late", "online"],
  ["online", "late"],
  ["late", "late"],
];
async function disrupt(tab, mode) {
  if (mode === "online") return;
  if (mode === "close") return tab.page.close();
  if (mode === "reload") return tab.page.reload();
  await tab.interrupt();
  await expect(dialog(tab.page)).toContainText("Disconnected");
  if (await cancel(tab.page).count())
    await expect(cancel(tab.page)).toBeDisabled();
  if (mode === "offline-reload") await tab.reload();
}
for (const targets of [["alpha"], ["alpha", "beta"]]) {
  for (const action of actions) {
    test.describe(
      action + (targets.length === 1 ? " resource" : " group"),
      () => {
        const initial = action === "Start" ? [] : targets;
        test.use({ initial: [initial, { scope: "test" }] });
        const stops = initial
          .slice()
          .reverse()
          .map((id) => "stop-" + id);
        const final = action === "Stop" ? [] : targets;
        const trace = [...stops, ...final.map((id) => "start-" + id)];
        const step = trace[0];
        if (targets.length > 1) {
          test("decline confirmation without dispatching", async ({
            stack,
          }) => {
            const { page } = await stack.open();
            await page
              .getByRole("checkbox", { name: "Select all - Services" })
              .check();
            await choose(page, "guard").uncheck();
            await confirmBatch(page, action, targets, false);
            await expect(dialog(page)).toHaveCount(0);
            await expect(batch(page, action, 2)).toBeEnabled();
            await page.getByRole("button", { name: "Clear selection" }).click();
            await expect(page.locator(".batch")).toHaveCount(0);
            await verify(stack, [page], initial, []);
          });
        }

        test("recover a failed hook after disconnect and retry", async ({
          stack,
        }) => {
          const [a, b] = await Promise.all([stack.open(), stack.open()]);
          stack.pause(step);
          stack.fail(step);
          await begin(a.page, action, targets);
          await progress(a.page, step, targets.length, action);
          await b.page.locator(".jobTitle").first().click();
          await a.interrupt();
          stack.release();
          await finish(b.page, "Error");
          await a.reconnect();
          await finish(a.page, "Error");
          await verify(stack, [a.page, b.page], initial, [step]);
          stack.recover(step);
          if (targets.length > 1) await confirmBatch(a.page, action, targets);
          else await begin(a.page, action, targets);
          await finish(a.page);
          await verify(stack, [a.page, b.page], final, [step, ...trace]);
        });

        if (action !== "Stop") {
          test("cancel from observer after reconnect during startup", async ({
            stack,
          }) => {
            const checkpoint = "start-" + targets.at(-1);
            stack.pause(checkpoint);
            const [a, b] = await Promise.all([stack.open(), stack.open()]);
            await begin(a.page, action, targets);
            await progress(a.page, checkpoint, targets.length, action);
            await b.page.locator(".jobTitle").first().click();
            await progress(b.page, checkpoint, targets.length, action);
            await disrupt(b, "offline");
            await b.reconnect();
            await progress(b.page, checkpoint, targets.length, action);
            await cancel(b.page).click();
            await Promise.all([
              finish(a.page, "Cancelled"),
              finish(b.page, "Cancelled"),
            ]);
            await verify(
              stack,
              [a.page, b.page],
              [],
              targets.length > 1 ? [...trace, "stop-alpha"] : trace,
            );
          });
        }
        for (const modes of disruptions) {
          test(modes.join(" / "), async ({ stack }) => {
            stack.pause(step);
            const tabs = await Promise.all([stack.open(), stack.open()]);
            const [a, b] = tabs.map((tab) => tab.page);
            await begin(a, action, targets);
            await progress(a, step, targets.length, action);
            await expect(actionButton(b, "Stop", "guard")).toBeDisabled();
            await expect(b.locator(".batch")).toHaveCount(0);
            await b.locator(".jobTitle").first().click();
            await progress(b, step, targets.length, action);
            await Promise.all(tabs.map((tab, i) => disrupt(tab, modes[i])));
            await Promise.all(
              tabs.map((tab, i) =>
                modes[i].startsWith("offline") ? tab.reconnect() : undefined,
              ),
            );
            const pages = tabs
              .filter((_, i) => !["late", "close"].includes(modes[i]))
              .map((tab) => tab.page);
            if (!pages.length) {
              const fresh = await stack.open();
              await fresh.page.locator(".jobTitle").first().click();
              pages.push(fresh.page);
            }
            for (const page of pages)
              await progress(page, step, targets.length, action);
            expect(stack.trace()).toEqual([step]);
            stack.release();
            await phase(pages[0], "Done");
            for (const [i, mode] of modes.entries())
              if (mode === "late") {
                await tabs[i].reconnect();
                pages.push(tabs[i].page);
              }
            for (const page of pages) {
              await phase(page, "Done");
              await expect(
                dialog(page)
                  .locator(".logMessage")
                  .filter({ hasText: /checkpoint-|released-/ }),
              ).toHaveText(["checkpoint-" + step, "released-" + step]);
              await finish(page);
            }
            await verify(stack, pages, final, trace);
            for (const id of targets) {
              await expect
                .poll(() => stack.pids(id).length)
                .toBe(action === "Restart" ? 2 : 1);
              if (action === "Restart")
                expect(new Set(stack.pids(id)).size).toBe(2);
            }
            if (!a.isClosed()) await expect(a.locator(".batch")).toHaveCount(0);
          });
        }
      },
    );
  }
}

test("detail page starts dependencies and only restarts and stops the requested process", async ({
  stack,
}) => {
  const [a, b] = await Promise.all([stack.open(), stack.open()]);
  await a.page.getByRole("button", { name: "Details - beta" }).click();
  const trace = [];
  for (const action of ["Start", "Restart", "Stop"]) {
    await actionButton(a.page, action, "beta").click();
    await finish(a.page);
    await expect(a.page.locator(".detailPage")).toBeVisible();
    if (action === "Start") trace.push("start-alpha");
    if (action !== "Start") trace.push("stop-beta");
    if (action !== "Stop") trace.push("start-beta");
    await verify(
      stack,
      [b.page],
      action === "Stop" ? ["alpha"] : ["alpha", "beta"],
      trace,
    );
  }
  expect(stack.pids("alpha")).toHaveLength(1);
  expect(new Set(stack.pids("beta")).size).toBe(2);
});

test.describe("mixed states", () => {
  test.use({ initial: [["alpha"], { scope: "test" }] });
  for (const action of actions) {
    test(
      action + " applies only to eligible visible rows",
      async ({ stack }) => {
        const [a, b] = await Promise.all([stack.open(), stack.open()]);
        await choose(b.page, "guard").check();
        await a.page
          .getByRole("checkbox", { name: "Select all - Services" })
          .check();
        await choose(a.page, "guard").uncheck();
        await expect(batch(a.page, "Start", 2)).toBeEnabled();
        await expect(batch(a.page, "Restart", 1)).toBeEnabled();
        await expect(batch(a.page, "Stop", 1)).toBeEnabled();
        await confirmBatch(
          a.page,
          action,
          action === "Start" ? ["alpha", "beta"] : ["alpha"],
        );
        await finish(a.page);
        await expect(choose(b.page, "guard")).toBeChecked();
        const expected = {
          Start: [["alpha", "beta"], ["start-beta"]],
          Stop: [[], ["stop-alpha"]],
          Restart: [["alpha"], ["stop-alpha", "start-alpha"]],
        };
        await verify(stack, [a.page, b.page], ...expected[action]);
      },
    );
  }
});

test("hidden rows and disabled actions stay out of the batch", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await page.getByRole("checkbox", { name: "Select all - Services" }).check();
  await page.getByRole("searchbox", { name: "Find resource" }).fill("alpha");
  await expect(page.locator(".batch")).toHaveCount(0);
  await expect(choose(page, "alpha")).not.toBeChecked();
  await page.getByRole("checkbox", { name: "Select all - Services" }).check();
  for (const action of ["Stop", "Restart"])
    await expect(batch(page, action, 0)).toBeDisabled();
  await confirmBatch(page, "Start", ["alpha"]);
  await finish(page);
  await page.getByRole("searchbox", { name: "Find resource" }).clear();
  await verify(stack, [page], ["alpha"], ["start-alpha"]);
});

test("observer offline for the entire operation catches up without replay", async ({
  stack,
}) => {
  const [a, b] = await Promise.all([stack.open(), stack.open()]);
  await b.interrupt();
  await expect(actionButton(b.page, "Start", "alpha")).toBeDisabled();
  await begin(a.page, "Start", ["alpha", "beta"]);
  await finish(a.page);
  await b.reconnect();
  await verify(
    stack,
    [a.page, b.page],
    ["alpha", "beta"],
    ["start-alpha", "start-beta"],
  );
  await begin(b.page, "Stop", ["alpha", "beta"]);
  await finish(b.page);
  await verify(
    stack,
    [a.page, b.page],
    [],
    ["start-alpha", "start-beta", "stop-beta", "stop-alpha"],
  );
});
