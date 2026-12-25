import { expect, test } from "playwright/test";

import { withStack } from "./stack.mjs";

const config = `
version: 1
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
tags:
  groups:
    one: {name: First, color: "#7C3AED"}
    two: {name: Second, color: "#0284C7"}
  infrastructure:
    queue: {name: Queue}
services:
  app:
    name: Client
    tags: [one, backend]
    links: ["i:trace"]
    urls:
      - https://example.invalid/one
      - https://example.invalid/two
    dependencies: ["i:bus"]
    control: {local: {read_only: false, run: 'exec sleep 90'}}
  other:
    tags: [two]
    control: {local: {read_only: false, run: 'exec sleep 90'}}
infrastructure:
  bus:
    name: Broker
    tags: [one,queue]
    control: {local: {read_only: false, run: 'exec sleep 90'}}
  trace:
    name: Tracing
    control: {local: {read_only: false, run: 'exec sleep 90'}}
`;
test("@golden group filters, links and force stop", async ({ page }) => {
  await withStack(config, ["app"], async ({ address, ws }) => {
    const states = () =>
      Object.fromEntries(
        JSON.parse(ws("status", "--json")).services.map((r) => [
          r.name,
          r.state,
        ]),
      );
    const client = JSON.parse(ws("status", "--json")).services.find(
      (s) => s.name === "app",
    );
    expect(client.links).toEqual(["i:trace"]);
    expect(client.urls).toEqual([
      "https://example.invalid/one",
      "https://example.invalid/two",
    ]);
    expect(states()["i:trace"]).toBe("stopped");
    ws("up", "i:trace");
    ws("stop", "i:trace");
    await page.goto(address);
    const nav = page.locator("nav");
    const rows = page.locator("[data-resource]");
    await expect(nav.locator("details")).toHaveCount(2);
    await expect(nav.locator("details[open]")).toHaveCount(0);
    await expect(page.getByText("#Queue", { exact: true })).toBeVisible();
    await expect(nav.locator(".tagDot").first()).toHaveCSS(
      "background-color",
      "rgb(124, 58, 237)",
    );
    await nav.getByText("First", { exact: true }).click();
    await expect(rows).toHaveCount(2);
    await expect(rows.locator(".name")).toHaveText([
      "Client#First#backend",
      "Broker#First#Queue",
    ]);
    await nav.getByText("Second", { exact: true }).click();
    await expect(rows).toHaveCount(3);
    await nav.locator("summary").last().click();
    await expect(nav.getByText("Tracing", { exact: true })).toHaveCount(0);
    await expect(nav.getByText("Broker", { exact: true })).toHaveCount(0);
    await nav.getByText("Queue", { exact: true }).click();
    await nav.locator("summary").first().click();
    await expect(nav.getByText("Client", { exact: true })).toHaveCount(0);
    await expect(nav.getByText("other", { exact: true })).toHaveCount(0);
    await nav.getByText("backend", { exact: true }).click();
    await nav.getByText("First", { exact: true }).click();
    await expect(rows).toHaveCount(0);
    await nav.getByText("First", { exact: true }).click();
    await expect(rows).toHaveCount(2);
    await nav.getByText("Queue", { exact: true }).click();
    await expect(rows).toHaveAttribute("data-resource", "app");
    await page.getByRole("button", { name: "Reset filters" }).click();
    await page.getByRole("button", { name: "Map", exact: true }).click();
    await expect(
      page.locator(".react-flow__edge-path[style*='stroke-dasharray']"),
    ).toHaveCount(1);
    await page.goBack();
    await page
      .getByRole("button", { name: "Stop Broker", exact: true })
      .click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("Client");
    await expect(dialog).not.toContainText("i:bus");
    const submit = dialog.locator(".forceStop button");
    await expect(submit).toBeDisabled();
    await dialog.getByRole("checkbox").check();
    await submit.click();
    await expect(dialog.getByRole("status")).toHaveText("Done");
    expect(states()).toMatchObject({ app: "running", "i:bus": "stopped" });
  });
});

test("an unassigned group remains visible in the sidebar", async ({ page }) => {
  const empty = `
version: 1
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
tags:
  groups:
    first: {name: First}
services:
  client:
    tags: [backend]
    control: {local: {read_only: false, run: 'sleep 90'}}
`;
  await withStack(empty, null, async ({ address }) => {
    await page.goto(address);
    const group = page.getByRole("button", { name: "First 0", exact: true });
    await expect(group).toBeVisible();
    await expect(group).toBeDisabled();
    await expect(page.locator("[data-resource]")).toHaveCount(1);
  });
});

test("group commands include filtered members and leave other groups alone", async ({
  page,
}) => {
  const fixture = config
    .replace("[one,queue]", '["one:bus",queue]')
    .replace(
      "name: Tracing\n    control: {local: {read_only: false",
      "name: Tracing\n    tags: [one]\n    control: {local: {read_only: true",
    );
  await withStack(fixture, ["other"], async ({ address, ws }) => {
    await page.goto(address);
    const button = (name) => page.getByRole("button", { name, exact: true });
    await button("First 3").click();
    await expect(
      page.getByRole("button", { name: /^Start stack/ }),
    ).toHaveCount(0);
    await page.getByRole("searchbox").fill("Client");
    await expect(page.locator("[data-resource]")).toHaveAttribute(
      "data-resource",
      "app",
    );
    const states = () =>
      Object.fromEntries(
        JSON.parse(ws("status", "--json")).services.map((r) => [
          r.name,
          r.state,
        ]),
      );
    for (const [action, state] of [
      ["Start", "running"],
      ["Restart", "running"],
      ["Stop", "stopped"],
    ]) {
      await button(action + " group (2)").click();
      const confirmation = page.locator(".confirmationTargets");
      await expect(confirmation.locator("li")).toHaveCount(2);
      await expect(confirmation).toContainText("Client");
      await expect(confirmation).toContainText("Broker");
      await expect(confirmation).not.toContainText(/Tracing|other/);
      await page.locator(".confirmation .primary").click();
      const panel = page.getByRole("dialog");
      await expect(panel.getByRole("status")).toHaveText("Done");
      expect(states()).toEqual({
        app: state,
        "i:bus": state,
        "i:trace": "stopped",
        other: "running",
      });
      await button("Close").click();
    }
  });
});

for (const named of [true, false]) {
  test(
    (named ? "named group" : "checked rows") +
      " offers one choice for a shared missing dependency",
    async ({ page }) => {
      const fixture = config
        .replace(
          'dependencies: ["i:bus"]',
          'dependencies: ["i:bus", "i:trace"]',
        )
        .replace(
          "tags: [one,queue]",
          'tags: [one,queue]\n    dependencies: ["i:trace"]',
        );
      await withStack(fixture, ["other"], async ({ address, ws }) => {
        await page.goto(address);
        const button = (name) =>
          page.getByRole("button", { name, exact: true });
        if (named) await button("First 2").click();
        const panel = page.getByRole("dialog");
        const states = () =>
          Object.fromEntries(
            JSON.parse(ws("status", "--json")).services.map((s) => [
              s.name,
              s.state,
            ]),
          );
        for (const action of ["Start", "Restart"]) {
          if (!named) {
            for (const id of ["app", "i:bus"])
              await page
                .getByRole("checkbox", { name: "Select " + id, exact: true })
                .check();
          }
          const trigger = button(action + (named ? " group" : "") + " (2)");
          await trigger.click();
          await expect(panel).toContainText("Client");
          await expect(panel).toContainText("Broker");
          if (action === "Restart") {
            await expect(panel.locator(".confirmationTargets li")).toHaveCount(
              2,
            );
            await panel.locator(".confirmation .primary").click();
          } else {
            await expect(
              panel
                .getByText("Dependencies not ready", { exact: true })
                .locator(".."),
            ).toHaveText("Dependencies not ready - Tracing");
            await page.keyboard.press("Escape");
            await expect(panel).toHaveCount(0);
            expect(states()).toMatchObject({
              app: "stopped",
              "i:bus": "stopped",
              "i:trace": "stopped",
            });
            await trigger.click();
            await button("Start without dependencies").click();
          }
          await expect(panel.getByRole("status")).toHaveText("Done");
          expect(states()).toEqual({
            app: "running",
            "i:bus": "running",
            "i:trace": "stopped",
            other: "running",
          });
          await button("Close").click();
        }
      });
    },
  );
}

test("escape cancels group commands without a browser prompt", async ({
  page,
}) => {
  await withStack(config, null, async ({ address, ws }) => {
    const prompts = [];
    page.on("dialog", async (dialog) => {
      prompts.push(dialog.type());
      await dialog.dismiss();
    });
    await page.setViewportSize({ width: 390, height: 800 });
    await page.goto(address);
    await page.getByRole("button", { name: "Filters", exact: true }).click();
    await page.getByRole("button", { name: "First 2", exact: true }).click();
    const start = page.getByRole("button", {
      name: "Start group (2)",
      exact: true,
    });
    await start.click();
    const modal = page.getByRole("dialog");
    await expect(modal).toBeVisible();
    await expect(modal.locator(".confirmationTargets li")).toHaveCount(2);
    await page.keyboard.press("Escape");
    await expect(modal).toHaveCount(0);
    expect(prompts).toEqual([]);
    expect(
      JSON.parse(ws("status", "--json")).services.every(
        (row) => row.state === "stopped",
      ),
    ).toBe(true);
  });
});

test("start group skips running members and disables when all are running", async ({
  page,
}) => {
  await withStack(config, ["i:bus"], async ({ address }) => {
    await page.goto(address);
    const button = (name) => page.getByRole("button", { name, exact: true });
    await button("First 2").click();
    await page.getByRole("searchbox").fill("Broker");
    await expect(page.locator("[data-resource]")).toHaveAttribute(
      "data-resource",
      "i:bus",
    );
    await button("Start group (1)").click();
    const targets = page.locator(".confirmationTargets li");
    await expect(targets).toHaveCount(1);
    await expect(targets).toContainText("Client");
    await page.locator(".confirmation .primary").click();
    const panel = page.getByRole("dialog");
    await expect(panel.getByRole("status")).toHaveText("Done");
    await expect(panel.locator(".stepFilter")).toHaveText(["Client"]);
    await button("Close").click();
    await expect(button("Start group (0)")).toBeDisabled();
    await expect(button("Restart group (2)")).toBeEnabled();
    await expect(button("Stop group (2)")).toBeEnabled();
  });
});

test("stop group skips stopped members and disables when none are running", async ({
  page,
}) => {
  await withStack(config, ["i:bus", "other"], async ({ address, ws }) => {
    await page.goto(address);
    const button = (name) => page.getByRole("button", { name, exact: true });
    await button("First 2").click();
    await page.getByRole("searchbox").fill("Client");
    await expect(page.locator("[data-resource]")).toHaveAttribute(
      "data-resource",
      "app",
    );
    await button("Stop group (1)").click();
    const targets = page.locator(".confirmationTargets li");
    await expect(targets).toHaveCount(1);
    await expect(targets).toContainText("Broker");
    await page.locator(".confirmation .primary").click();
    const panel = page.getByRole("dialog");
    await expect(panel.getByRole("status")).toHaveText("Done");
    await expect(panel.locator(".stepFilter")).toHaveText(["Broker"]);
    await button("Close").click();
    await expect(button("Stop group (0)")).toBeDisabled();
    await expect(button("Start group (2)")).toBeEnabled();
    await expect(button("Restart group (0)")).toBeDisabled();
    expect(
      JSON.parse(ws("status", "--json"))
        .services.filter((row) => row.state === "running")
        .map((row) => row.name),
    ).toEqual(["other"]);
  });
});

test("restart group leaves a stopped dependency in the group stopped", async ({
  page,
}) => {
  await withStack(config, ["other"], async ({ address, ws }) => {
    ws("up", "--no-deps", "app");
    await page.goto(address);
    const button = (name) => page.getByRole("button", { name, exact: true });
    await button("First 2").click();
    await button("Restart group (1)").click();
    const panel = page.getByRole("dialog");
    const targets = panel.locator(".confirmationTargets li");
    await expect(targets).toHaveCount(1);
    await expect(targets).toContainText("Client");
    await panel.locator(".confirmation .primary").click();
    await expect(panel.getByRole("status")).toHaveText("Done");
    await expect(panel.locator(".stepFilter")).toHaveText(["Client"]);
    expect(
      JSON.parse(ws("status", "--json"))
        .services.filter((r) => r.state === "running")
        .map((r) => r.name),
    ).toEqual(["app", "other"]);
  });
});

test("resource pairs and the operation log tail fit the drawer", async ({
  page,
}) => {
  const services = Array.from(
    { length: 13 },
    (_, index) => `
  worker${index}:
    name: Test worker ${index}
    endpoints: {http: {url: 'http://127.0.0.1:${18000 + index}/health'}}
    control:
      local:
        read_only: false
        run: 'exec sleep 90'
        actions:
          inspect: {name: Inspect, command: 'echo inspected'}
`,
  ).join("");
  const fixture = config.split("tags:")[0] + "services:" + services;
  await withStack(fixture, null, async ({ address }) => {
    await page.setViewportSize({ width: 794, height: 854 });
    await page.goto(address);
    await page
      .getByRole("button", { name: "Details - worker0", exact: true })
      .click();
    const panels = page.locator(".pageGrid > section");
    await expect(panels.locator("h2, h3")).toHaveText([
      "Actions",
      "Endpoints",
      "Dependencies (0)",
      "Used by (0)",
      "Process",
      "Launch configuration",
    ]);
    const tops = await panels.evaluateAll((items) =>
      items.map((el) => el.offsetTop),
    );
    expect(tops[0]).toBe(tops[1]);
    expect(tops[2]).toBe(tops[3]);
    await page.goto(address);
    await page.getByRole("button", { name: "Start stack (13)" }).click();
    await page.locator(".confirmation .primary").click();
    const panel = page.getByRole("dialog");
    await expect(panel.getByRole("status")).toHaveText("Done", {
      timeout: 15000,
    });
    await expect(panel.locator(".step")).toHaveCount(13);
    await expect(panel.locator(".jobResources")).toHaveJSProperty(
      "open",
      false,
    );
    await expect(panel.locator("pre")).toHaveCount(0);
    const tail = panel.locator(".logRow").last();
    await expect(tail).toBeInViewport({ ratio: 1 });
    const body = panel.locator(".logBody");
    const height = await body.evaluate((el) => el.clientHeight);
    expect(height).toBeGreaterThan(400);
    await panel.locator(".jobSummary").click();
    await expect(panel.locator(".step").first()).toBeVisible();
    expect(await body.evaluate((el) => el.clientHeight)).toBeLessThan(height);
    await panel.locator(".jobSummary").click();
    await page.setViewportSize({ width: 390, height: 700 });
    await expect(tail).toBeInViewport({ ratio: 1 });
  });
});
