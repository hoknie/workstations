import { expect, test } from "playwright/test";

import { open } from "./portal-fixture.mjs";

const button = (page, name) => page.getByRole("button", { name, exact: true });
const service = {
  name: "i:db",
  title: "Database",
  tags: ["data"],
  dependencies: [],
  ports: [],
  actions: [],
  scope: "local",
  kind: "docker",
  control: "compose",
  state: "running",
  allowed: ["runtime", "logs", "restart", "stop"],
};
const data = {
  allowed: [],
  profile: "dev",
  profiles: [{ id: "dev", name: "Dev" }],
  scopes: [{ id: "local", name: "Local" }],
  target: "local",
  services: [service],
};

test("Portal paginates filtered activity and resets search", async ({
  page,
}) => {
  await page.setViewportSize({ width: 532, height: 764 });
  const operations = Array.from({ length: 21 }, (_, i) => ({
    workspace: "a",
    action: "up",
    status: "succeeded",
    actor: "local",
    id: String(i),
    resource: "entry-" + i,
    created: 1,
  }));
  await open(
    page,
    "/activity",
    (key) => key === "/operations" && { json: operations },
  );
  const rows = page.locator(".pt-main .pt-row");
  await expect(rows).toHaveCount(20);
  const card = await page.locator(".pt-main .uiCard").boundingBox();
  const pager = await page.locator(".pt-pagination").boundingBox();
  expect(pager.y - card.y - card.height).toBeGreaterThanOrEqual(16);
  expect(
    Math.abs(pager.x + pager.width / 2 - card.x - card.width / 2),
  ).toBeLessThan(1);
  await button(page, "Next").click();
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText("entry-20");
  await page.getByRole("searchbox").fill("entry-10");
  await expect(rows).toContainText("entry-10");
  await page.getByRole("searchbox").clear();
  await expect(button(page, "Previous")).toBeDisabled();
});

test("Portal shows five issues and opens the full list", async ({ page }) => {
  const services = Array.from({ length: 6 }, (_, i) => ({
    ...service,
    state: "dead",
    name: "db" + i,
  }));
  await open(
    page,
    "/",
    (key) => key === "/workspaces/a" && { json: { ...data, services } },
  );
  const block = page
    .locator(".pt-section")
    .filter({ hasText: "Attention needed" });
  await expect(block.locator(".pt-row")).toHaveCount(5);
  await button(block, "View all").click();
  await expect(page).toHaveURL(/\/issues$/);
  await expect(page.locator(".pt-main .pt-row")).toHaveCount(6);
});

test("Portal collapses empty issues without hiding the manual toggle", async ({
  page,
}) => {
  await open(page, "/");
  const toggle = button(page, "Attention needed");
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await toggle.click();
  await expect(page.getByText("No issues detected")).toBeVisible();
});

for (const width of [390, 532, 1512])
  test(
    "Portal terminal commands and navigation at " + width,
    async ({ page }) => {
      await page.setViewportSize({ width, height: 854 });
      const gate = Promise.withResolvers();
      let requests = 0;
      const errors = await open(
        page,
        "/w/a/resources?pick=docker%3Adata",
        async (key, request) => {
          if (key === "/workspaces/a") return { json: data };
          if (key === "/operations") return { json: [] };
          if (
            key === "/workspaces/a/query" &&
            request.postDataJSON().action === "runtime"
          ) {
            await gate.promise;
            if (++requests === 1)
              return { status: 503, json: { error: "Temporary failure" } };
            return {
              json: {
                logs: "ws logs --follow -- 'i:db'",
                containers: [
                  {
                    name: "db",
                    id: "a",
                    shell: "docker exec -it db sh",
                    logs: "docker logs --tail 100 -f db",
                    networks: [],
                    ports: [],
                    volumes: [],
                  },
                ],
              },
            };
          }
        },
      );
      const shell = button(page, "Container shell - Database");
      await expect(shell).toBeVisible();
      expect(requests).toBe(0);
      if (width > 1000) {
        const summary = page
          .locator("nav summary")
          .filter({ hasText: "Infrastructure" });
        await expect(summary).toContainText("1 / 1");
        const centers = await summary.evaluate((el) =>
          Array.from(el.children, (c) => {
            const box = c.getBoundingClientRect();
            return box.y + box.height / 2;
          }),
        );
        expect(Math.max(...centers) - Math.min(...centers)).toBeLessThan(2);
      }
      if (width < 780) {
        const actions = await page.locator(".row .end").boundingBox();
        const connections = await page
          .locator(".row .connections")
          .boundingBox();
        expect(actions.y).toBeGreaterThan(connections.y + connections.height);
      }
      await shell.click();
      const dialog = page.getByRole("dialog");
      await expect(dialog.locator('[role="status"] .uiSpinner')).toBeVisible();
      gate.resolve();
      await button(dialog, "Retry").click();
      await expect(dialog.locator(".copyValue.framed")).toBeVisible();
      await expect(dialog).toContainText("docker exec -it db sh");
      await page.keyboard.press("Escape");
      await expect(dialog).toHaveCount(0);
      await button(page, "Logs command - Database").click();
      await expect(dialog).toContainText("ws logs --follow");
      await expect(dialog).toContainText("docker logs --tail 100 -f db");
      await button(dialog, "Close").click();
      await button(page, "Details - i:db").click();
      await expect(page.locator(".pt-path strong")).toHaveText("Database");
      await expect(shell).toBeVisible();
      if (width > 1000) {
        await page
          .locator(".pt-path")
          .getByRole("link", { name: "Resources" })
          .click();
        await expect(page.locator(".resourceList")).toBeVisible();
        await button(page, "Map").click();
        await page.locator(".mapCard").click();
        await shell.click();
        await expect(dialog).toContainText("docker exec -it db sh");
        await page.keyboard.press("Escape");
        await button(page, "Open resource details").click();
        await expect(page.locator(".pt-path")).toHaveText(
          "PersonalAlphaMapDatabase",
        );
      }
      expect(
        await page.evaluate(
          () => globalThis.document.documentElement.scrollWidth,
        ),
      ).toBeLessThanOrEqual(width);
      expect(errors).toEqual([]);
    },
  );

test("Portal hides commands without runtime permission", async ({ page }) => {
  await open(
    page,
    "/w/a/resources",
    (key) =>
      key === "/workspaces/a" && {
        json: { ...data, services: [{ ...service, allowed: ["logs"] }] },
      },
  );
  await expect(button(page, "Logs Database")).toBeVisible();
  await expect(page.locator(".terminalCommand")).toHaveCount(0);
});

for (const [width, height] of [
  [532, 505],
  [1512, 854],
])
  test("Portal map aligns all six actions at " + width, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await open(page, "/w/a/map?pick=docker%3Adata", (key) =>
      key === "/workspaces/a"
        ? {
            json: {
              ...data,
              services: [{ ...service, description: "Database for testing" }],
            },
          }
        : key === "/operations"
          ? { json: [] }
          : null,
    );
    const canvas = page.locator(".mapCanvas");
    await expect(canvas).toBeVisible();
    expect((await canvas.boundingBox()).height).toBeGreaterThanOrEqual(360);
    await page.locator(".mapCard").click();
    const panel = page.locator(".mapInspector");
    const buttons = panel.locator(".mapActions button");
    await expect(buttons).toHaveCount(6);
    const positions = await buttons.evaluateAll((nodes) =>
      nodes.map((node) => node.getBoundingClientRect().top),
    );
    expect(Math.max(...positions) - Math.min(...positions)).toBeLessThan(1);
    const [logs, restart, stop, info] = await buttons.evaluateAll((nodes) =>
      nodes.slice(2).map((node) => node.getBoundingClientRect()),
    );
    expect(restart.x - logs.right).toBeGreaterThan(info.x - stop.right);
    expect(info.x - stop.right).toBeCloseTo(stop.x - restart.right, 0);
    const details = button(panel, "Open resource details");
    await expect(details).toBeInViewport({ ratio: 1 });
    await expect(details).toHaveText("");
    await details.click();
    await expect(page.locator(".detailPage h1")).toHaveText("Database");
  });

test("Workspace renders while the immediate first background poll is pending", async ({
  page,
}) => {
  const reads = [];
  let release;
  const pending = new Promise((resolve) => {
    release = resolve;
  });
  const errors = await open(page, "/w/a/resources", (key, request) => {
    if (key !== "/workspaces/a") return;
    const path = new URL(request.url()).pathname;
    reads.push(path);
    if (path.endsWith("/layout"))
      return {
        json: { ...data, services: [{ ...service, state: "unreported" }] },
      };
    return pending.then(() => ({ json: data }));
  });
  await expect(
    page.getByText("No status", { exact: true }).first(),
  ).toBeVisible();
  await expect.poll(() => reads.length, { timeout: 1200 }).toBe(2);
  expect(reads[0]).toBe("/api/portal/workspaces/a/layout");
  release();
  await expect(
    page.getByText("Running", { exact: true }).first(),
  ).toBeVisible();
  expect(reads[1]).toBe("/api/portal/workspaces/a");
  expect(errors).toEqual([]);
});
