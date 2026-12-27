import { expect } from "playwright/test";

async function prepareBatch(page, open, action) {
  const gate = Promise.withResolvers();
  const submitted = Promise.withResolvers();
  const writes = [];
  let job, followup;
  let cancelled = false;
  await page.addInitScript(() => {
    const key =
      "portal." + JSON.stringify(["", "local", ["offline", "a", null]]);
    localStorage.setItem(
      key,
      JSON.stringify({
        updated: Date.now() / 1000,
        data: { services: [] },
      }),
    );
  });
  const errors = await open(page, "/w/a/resources", async (key, request) => {
    if (key === "/preferences") return { json: { offline: true } };
    if (key === "/workspaces/a") {
      await gate.promise;
      const services = ["api", "web"].map((name) => ({
        name,
        tags: [],
        dependencies: [],
        ports: [],
        title: name,
        tasks: [],
        scope: "local",
        kind: "app",
        control: "local",
        state: action && action !== "Start" && !job ? "running" : "stopped",
        stack_start: true,
        allowed: ["up", "restart", "stop"],
      }));
      return {
        json: {
          allowed: [],
          profile: "dev",
          profiles: [{ id: "dev", name: "Dev" }],
          scopes: [{ id: "local", name: "Local" }],
          target: "local",
          services,
        },
      };
    }
    if (key === "/operations") return { json: [job, followup].filter(Boolean) };
    if (key === "/operations/live/cancel") {
      cancelled = true;
      job.status = "cancelled";
      if (followup) followup.status = "succeeded";
      return { json: job };
    }
    if (
      ["/notifications/page/all/0", "/notifications/page/unread/0"].includes(
        key,
      ) &&
      cancelled
    )
      return {
        json: {
          revision: "test",
          unread: { a: 1 },
          total: 1,
          items: [
            {
              id: "local:live",
              workspace: "a",
              created: 1,
              message: "a: cancelled",
            },
          ],
        },
      };
    if (key === "/workspaces/a/operations") {
      writes.push(request.postDataJSON());
      if (writes.at(-1).batch_id) {
        followup = {
          ...job,
          id: "next",
          action: writes.at(-1).action,
          resources: ["api"],
          progress: {},
          status: "running",
        };
        return { json: followup };
      }
      if (action) {
        job = {
          id: "live",
          actor: "local",
          workspace: "a",
          created: 1,
          action: action.toLowerCase(),
          status: "running",
          resources: ["api", "web"],
          progress:
            action === "Start"
              ? { api: "starting", web: "queued" }
              : {
                  api: action === "Restart" ? "stopped" : "stopping",
                  web: "stopping",
                },
        };
        return { json: job };
      }
      await submitted.promise;
      return { status: 503, json: { error: "Temporary failure" } };
    }
  });
  await expect(page.locator(".pt-workspace .loading")).toBeVisible();
  await expect(page.getByText(/Offline/)).toHaveCount(0);
  gate.resolve();
  await expect
    .poll(() => errors[0] || page.locator(".resourceList").count())
    .toBe(1);
  return {
    writes,
    submitted,
    errors,
    advance: () => {
      job.progress =
        action === "Stop"
          ? { api: "stopped", web: "stopping" }
          : { api: "running", web: "starting" };
    },
  };
}

export async function checkBatch(page, open, action) {
  const { writes, errors, advance } = await prepareBatch(page, open, action);
  await page
    .getByRole("button", { name: action + " stack (2)", exact: true })
    .click();
  await expect.poll(() => writes.length).toBe(1);
  expect(writes[0].action).toBe(action.toLowerCase());
  expect(writes[0].confirm).toBeUndefined();
  await expect(page.locator(".pt-bell-active")).toBeVisible();
  await expect(page.locator("dialog, .liveBar")).toHaveCount(0);
  await expect(
    page.locator(".intro [aria-busy=true] .uiSpinner"),
  ).toBeVisible();
  await expect(page.locator(".buttons [aria-busy=true]")).toHaveCount(2);
  for (const name of ["api", "web"]) {
    const control = page.getByRole("button", {
      name: action + " " + name,
      exact: true,
    });
    await expect(control).toBeDisabled();
    await expect(control.locator(".uiSpinner")).toBeVisible();
  }
  advance();
  await expect(page.locator(".buttons [aria-busy=true]")).toHaveCount(1);
  await expect(
    page
      .getByRole("button", { name: action + " web", exact: true })
      .locator(".uiSpinner"),
  ).toBeVisible();
  await expect(
    page.locator(".intro [aria-busy=true] .uiSpinner"),
  ).toBeVisible();
  const next = action === "Stop" ? "Start" : "Stop";
  const control = page.getByRole("button", {
    name: next + " api",
    exact: true,
  });
  if (next === "Stop")
    await expect(
      page.getByRole("button", { name: "Restart api", exact: true }),
    ).toBeEnabled();
  await expect(control).toBeEnabled();
  await control.click();
  await expect.poll(() => writes.length).toBe(2);
  expect(writes[1]).toMatchObject({
    batch_id: "live",
    resources: ["api"],
    action: next.toLowerCase(),
    expected_profile: "dev",
  });
  expect(writes[1].queue).toBeUndefined();
  await expect(control).toBeDisabled();
  await expect(control.locator(".uiSpinner")).toBeVisible();
  await expect(
    page.getByRole("button", { name: action + " web", exact: true }),
  ).toBeDisabled();
  await expect(page.locator("dialog")).toHaveCount(0);
  await page.locator(".pt-bell").click();
  const card = page
    .locator(".operationNotice")
    .filter({ hasText: /1 \/ 2|Cancelled/ });
  await expect(page.locator(".operationNotice")).toHaveCount(2);
  await expect(card).toContainText("1 / 2");
  await expect(card).toContainText(action === "Stop" ? "Stopped" : "Starting");
  await card.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(card).toHaveCount(1);
  await expect(card).toContainText("Cancelled");
  await page.keyboard.press("Escape");
  await expect(page.locator("dialog")).toHaveCount(0);
  await expect(page.locator("button[aria-busy=true]")).toHaveCount(0);
  expect(errors).toEqual([]);
}

export async function checkStart(page, open, start) {
  const { writes, submitted, errors } = await prepareBatch(page, open);
  await page.getByRole("button", { name: start, exact: true }).click();
  await expect.poll(() => writes.length).toBe(1);
  expect(writes[0].resources).toEqual(
    start === "Start api" ? ["api"] : ["api", "web"],
  );
  expect(writes[0].confirm).toBeUndefined();
  await expect(page.locator("dialog")).toHaveCount(0);
  const busy = page.locator("button[aria-busy=true]");
  await expect(busy).toHaveCount(start === "Start api" ? 1 : 3);
  const icon = page
    .getByRole("button", { name: "Start api", exact: true })
    .locator(".uiSpinner");
  await expect(icon).toBeVisible();
  await expect(icon).toHaveCSS("animation-name", "uiSpin");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(icon).toHaveCSS("animation-name", "none");
  submitted.resolve();
  await expect(busy).toHaveCount(0);
  await expect(page.locator(".pt-bell .pt-unread")).toBeVisible();
  await expect(page.locator("dialog")).toHaveCount(0);
  await page.locator(".pt-bell").click();
  await expect(page.locator("dialog [role=alert]")).toBeVisible();
  expect(errors).toEqual([]);
}

export async function checkCompactBatch(page, open) {
  const resources = Array.from({ length: 7 }, (_, i) => "service-" + i);
  const errors = await open(page, "/activity", (key) => {
    if (key === "/workspaces/a")
      return {
        json: {
          profile: "dev",
          services: resources.map((name) => ({
            name,
            title: name,
            allowed: ["logs"],
          })),
        },
      };
    if (key === "/operations")
      return {
        json: [
          {
            id: "batch",
            workspace: "a",
            actor: "local",
            status: "running",
            action: "restart",
            created: 1,
            resources,
            profile: "dev",
            progress: Object.fromEntries(
              resources.slice(0, 4).map((name) => [name, "running"]),
            ),
            waits: { "service-6": { kind: "slot", limit: 2 } },
          },
        ],
      };
  });
  await page.locator(".pt-bell").click();
  const card = page.locator(".operationNotice");
  const list = card.getByRole("region", { name: "Resources" });
  const cancel = card.getByRole("button", { name: "Cancel" });
  await expect(list.locator(".noticeLine")).toHaveCount(7);
  await expect(
    list.getByRole("button", { name: "Logs service-6" }),
  ).toHaveCount(1);
  await expect(card.getByRole("progressbar")).toBeInViewport();
  await expect(cancel).toBeInViewport();
  const before = await cancel.boundingBox();
  expect((await card.boundingBox()).height).toBeLessThan(350);
  await list.focus();
  await page.keyboard.press("End");
  await expect(list.locator(".waitReason")).toBeInViewport();
  expect(await list.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  expect((await cancel.boundingBox()).y).toBe(before.y);
  await card.locator(".pt-notice").click();
  await expect(list).toHaveCount(0);
  expect(errors).toEqual([]);
}
