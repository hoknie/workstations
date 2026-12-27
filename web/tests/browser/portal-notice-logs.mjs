import { expect } from "playwright/test";

export async function checkNoticeLogs(page, open) {
  const requests = [];
  let read = false;
  const errors = await open(page, "/activity", (key, request) => {
    if (key === "/workspaces/a")
      return {
        json: {
          profile: "dev",
          services: [
            { name: "api", title: "Orders", allowed: ["logs"] },
            { name: "db", title: "Private", allowed: [] },
            { name: "web", title: "Frontend", allowed: ["logs"] },
          ],
        },
      };
    if (key === "/operations")
      return {
        json: [
          {
            id: "job",
            workspace: "a",
            profile: "dev",
            actor: "local",
            action: "start",
            resources: ["db", "api"],
            status: "failed",
            progress: { api: "failed" },
            created: 1,
          },
          {
            id: "old",
            workspace: "a",
            profile: "other",
            actor: "local",
            action: "start",
            resources: ["web"],
            status: "failed",
            created: 1,
          },
        ],
      };
    if (
      ["/notifications/page/all/0", "/notifications/page/unread/0"].includes(
        key,
      )
    )
      return {
        json: {
          revision: "test",
          unread: { a: 1 },
          total: 2,
          items: ["job", "old"].map((id) => ({
            id: "local:" + id,
            workspace: "a",
            created: 1,
            read: id === "job" && read,
          })),
        },
      };
    if (key === "/notifications/local%3Ajob") {
      read = true;
      return { json: {} };
    }
    if (key === "/workspaces/a/query") {
      const body = request.postDataJSON();
      requests.push(body);
      if (body.log_offset)
        return {
          json: {
            output: "INFO boot\n",
            boundary: "ERROR port busy",
            has_more: false,
          },
        };
      if (requests.length > 2)
        return { status: 403, json: { error: "common.logsDenied" } };
      return { json: { output: "ERROR port busy\n", has_more: true } };
    }
  });
  await page.locator(".pt-bell").click();
  const logs = page.getByRole("button", { name: "Logs Orders", exact: true });
  await expect(logs).toBeVisible();
  await expect(
    page.getByRole("button", { name: /Logs (Private|Frontend)/ }),
  ).toHaveCount(0);
  expect(requests).toEqual([]);
  await logs.click();
  const viewer = page.getByRole("dialog", { name: /Logs .*Alpha .*Orders/ });
  await expect(viewer.locator(".logBody")).toContainText("port busy");
  expect(requests[0]).toMatchObject({
    action: "logs",
    names: ["api"],
    resource: "api",
    expected_profile: "dev",
  });
  await viewer.getByRole("button", { name: /earlier lines/i }).click();
  await expect(viewer.locator(".logBody")).toContainText("boot");
  expect(requests[1].log_offset).toBe(1);
  await page.keyboard.press("Escape");
  await expect(viewer).toHaveCount(0);
  await expect(logs).toBeVisible();
  await logs.click();
  await expect(viewer.getByRole("alert")).toContainText("logs denied");
  await expect(viewer).not.toContainText("port busy");
  await page.keyboard.press("Escape");
  await expect(
    page.getByRole("dialog", { name: "Notifications" }),
  ).toBeVisible();
  expect(errors).toEqual([]);
}
