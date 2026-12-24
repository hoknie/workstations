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
test("shared filters, soft links and explicit force stop", async ({ page }) => {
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
    const rows = page.locator(".resourceMeta small");
    await expect(nav.locator("details")).toHaveCount(2);
    await expect(nav.locator("details[open]")).toHaveCount(0);
    await expect(page.getByText("#Queue", { exact: true })).toBeVisible();
    await expect(nav.locator(".tagDot").first()).toHaveCSS(
      "background-color",
      "rgb(124, 58, 237)",
    );
    await nav.getByText("First", { exact: true }).click();
    await expect(rows).toHaveText(["app", "i:bus"]);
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
    await expect(rows).toHaveText(["app", "other", "i:bus"]);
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
