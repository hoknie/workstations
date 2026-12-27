import { resolve } from "node:path";
import { buildSync } from "esbuild";
import { expect, test } from "playwright/test";

import { checkNoticeLogs } from "./portal-notice-logs.mjs";
import { checkBatch, checkCompactBatch, checkStart } from "./portal-start.mjs";

// Use the real Portal and dashboard components with controlled HTTP timing.
// No process, credentials or current workspace is needed.
const root = resolve(import.meta.dirname, "../..");
const bundle = buildSync({
  stdin: {
    resolveDir: root,
    loader: "jsx",
    contents: `
 import React from "react";
 import {createRoot} from "react-dom/client";
 import {Portal} from "#portal/Portal";
 import {portalApi} from "#api/portal";
 import {ProfileSelector} from "#features/resources/ProfileSelector";
 const root=createRoot(document.getElementById("root"));
 const api=portalApi("");
 const me={admin:true,id:"local",name:"Local",intervals:{background:3600}};
 window.profile=profile=>root.render(<ProfileSelector apply="b" workspace={{online:true,data:{profile,profiles:[{id:"a",name:"A"},{id:"b",name:"B"}]}}}/>);
 if(location.pathname==="/profiles")window.profile("a");
 else root.render(<Portal api={api} me={me} token=""/>);
 `,
  },
  inject: [resolve(root, "src/ui/styles/global.mjs")],
  bundle: true,
  write: false,
  outdir: "out",
}).outputFiles;
const script = bundle.find((file) => file.path.endsWith(".js")).text;
const styles = bundle.find((file) => file.path.endsWith(".css")).text;

async function open(page, path, handle) {
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.routeWebSocket("**/ws/portal", () => {});
  await page.route("**/*", async (route) => {
    const request = route.request();
    if (request.isNavigationRequest())
      return route.fulfill({
        contentType: "text/html",
        body: '<!doctype html><meta name="viewport" content="width=device-width"><div id="root"></div>',
      });
    const key = new URL(request.url()).pathname.slice("/api/portal".length);
    const response = await handle?.(key, request);
    if (response) return route.fulfill(response);
    const defaults = {
      "/preferences": {},
      "/notifications/page/all/0": {
        items: [],
        total: 0,
        unread: {},
        revision: "empty",
      },
      "/workspaces": [{ name: "Alpha", id: "a", kind: "local" }],
      "/workspaces/a": { services: [] },
      "/operations": [
        {
          id: "job",
          workspace: "a",
          action: "up",
          actor: "local",
          status: "running",
          created: 1,
        },
      ],
    };
    await route.fulfill({ json: defaults[key] ?? [] });
  });
  await page.goto("http://localhost" + path);
  await page.addStyleTag({ content: styles });
  await page.addScriptTag({ content: script });
  return errors;
}
const button = (container, name) =>
  container.getByRole("button", { name, exact: true });
const failed = { status: 503, json: { error: "Temporary failure" } };

for (const width of [390, 652, 1440]) {
  test(
    "Compact batch scrolls services independently at " + width,
    async ({ page }) => {
      await page.setViewportSize({ width, height: 854 });
      await checkCompactBatch(page, open);
    },
  );
}

for (const width of [390, 1440]) {
  test.describe("Portal recovery " + width, () => {
    test.use({
      viewport: { width, height: 844 },
      colorScheme: width === 390 ? "dark" : "light",
    });

    test("failed notification opens only authorized service logs", async ({
      page,
    }) => {
      await checkNoticeLogs(page, open);
    });

    for (const start of ["Start stack (2)", "Start api"])
      test(
        start + " waits for live status and reports rejection in notifications",
        async ({ page }) => checkStart(page, open, start),
      );

    for (const action of ["Start", "Stop", "Restart"]) {
      test(
        action + " batch clears each completed loader before the batch ends",
        async ({ page }) => {
          await checkBatch(page, open, action);
        },
      );
    }

    test("save waits for the revision, retries reads only and protects a new draft on navigation", async ({
      page,
    }) => {
      const gate = Promise.withResolvers();
      let writes = 0,
        reads = 0;
      const errors = await open(
        page,
        "/administration",
        async (key, request) => {
          if (key !== "/config") return;
          if (request.method() === "POST") {
            const body = request.postDataJSON();
            if (!body.check) writes++;
            return { json: {} };
          }
          if (++reads === 2) {
            await gate.promise;
            return failed;
          }
          return {
            json: {
              revision: reads,
              yaml: writes ? "organization: B" : "organization: A",
            },
          };
        },
      );
      const editor = page.locator("textarea");
      await editor.fill("organization: B");
      await button(page, "Validate").click();
      await button(page, "Save").click();
      await expect.poll(() => reads).toBe(2);
      await expect(editor).toBeDisabled();
      gate.resolve();
      await expect(page.getByRole("alert")).toContainText("Temporary failure");
      await button(page, "Retry").click();
      await expect(editor).toBeEnabled();
      expect(writes).toBe(1);
      await editor.fill("organization: C");
      await page.keyboard.press("Control+k");
      await page.locator("dialog .link").first().click();
      const prompt = page.getByRole("dialog", {
        name: "Discard unsaved changes?",
      });
      await button(prompt, "Cancel").click();
      await expect(editor).toHaveValue("organization: C");
      expect(errors).toEqual([]);
    });

    test("Back keeps an edited configuration on cancellation and leaves on discard", async ({
      page,
    }) => {
      const errors = await open(page, "/workspaces", (key) =>
        key === "/config"
          ? { json: { revision: 1, yaml: "organization: A" } }
          : null,
      );
      if (width === 390) await button(page, "Toggle sidebar").click();
      await button(page, "Administration").click();
      const editor = page.locator("textarea");
      await editor.fill("organization: C");
      await page.goBack();
      const prompt = page.getByRole("dialog", {
        name: "Discard unsaved changes?",
      });
      await button(prompt, "Cancel").click();
      await expect(page).toHaveURL(/\/administration$/);
      await expect(editor).toHaveValue("organization: C");
      await page.goBack();
      await button(prompt, "Discard changes").click();
      await expect(page.locator(".pt-card")).toHaveCount(1);
      await expect(page).toHaveURL(/\/workspaces$/);
      expect(errors).toEqual([]);
    });

    test("a delayed removal cannot dismiss a different drawer", async ({
      page,
    }) => {
      const gate = Promise.withResolvers();
      let removed = false,
        refreshes = 0;
      const errors = await open(page, "/workspaces", async (key, request) => {
        if (key === "/workspaces" && removed) refreshes++;
        if (request.method() === "DELETE") {
          removed = true;
          await gate.promise;
          return { json: {} };
        }
      });
      await button(page, "Workspace options").click();
      await button(page, "Remove from Portal").click();
      await page.locator("dialog input").fill("Alpha");
      await button(page, "Remove").click();
      await expect.poll(() => removed).toBe(true);
      await page.keyboard.press("Escape");
      await page.keyboard.press("Control+k");
      const search = page.locator("dialog input");
      await search.fill("new draft");
      gate.resolve();
      await expect.poll(() => refreshes).toBeGreaterThan(0);
      await expect(search).toHaveValue("new draft");
      expect(errors).toEqual([]);
    });

    test("failed polling preserves the selected operation and reason until retry", async ({
      page,
    }) => {
      let unavailable = false;
      const errors = await open(page, "/activity", (key) =>
        key === "/operations" && unavailable ? failed : null,
      );
      await page.locator(".pt-row").click();
      const dialog = page.getByRole("dialog");
      await dialog.locator("input").fill("reason");
      unavailable = true;
      await page.evaluate(() => globalThis.dispatchEvent(new Event("online")));
      await expect(dialog.getByRole("alert")).toContainText(
        "Temporary failure",
      );
      await expect(dialog.locator("input")).toHaveValue("reason");
      await expect(button(dialog, "Cancel")).toBeDisabled();
      unavailable = false;
      await button(dialog, "Retry").click();
      await expect(dialog.getByRole("alert")).toHaveCount(0);
      await expect(dialog.locator("input")).toHaveValue("reason");
      await page.keyboard.press("Escape");
      await expect(dialog).toHaveCount(0);
      expect(errors).toEqual([]);
    });

    test("edit failure, Escape and explicit dismissal preserve the draft until confirmed", async ({
      page,
    }) => {
      let saves = 0;
      const errors = await open(page, "/workspaces", (key, request) => {
        if (key === "/workspaces" && request.method() === "POST") {
          saves++;
          return failed;
        }
      });
      await button(page, "Workspace options").click();
      await button(page, "Edit").click();
      const form = page.getByRole("dialog", { name: "Edit workspace" });
      const name = form.locator('[name="name"]');
      await name.fill("Changed");
      await button(form, "Save").click();
      await expect(form.getByRole("alert")).toBeVisible();
      await page.keyboard.press("Escape");
      const prompt = page.getByRole("dialog", {
        name: "Discard unsaved changes?",
      });
      await expect(prompt).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(name).toHaveValue("Changed");
      await form.locator(".drawerTitle button").click();
      await button(prompt, "Discard changes").click();
      await expect(page.locator("dialog")).toHaveCount(0);
      expect(saves).toBe(1);
      expect(errors).toEqual([]);
    });

    test("a profile transition invalidates the old restart choice", async ({
      page,
    }) => {
      const errors = await open(page, "/profiles");
      const trigger = page.locator("#root button");
      await trigger.click();
      await expect(page.locator("dialog")).toBeVisible();
      await page.evaluate(() => globalThis.profile("b"));
      await expect(trigger).toBeDisabled();
      await expect(page.locator("dialog")).toHaveCount(0);
      await page.evaluate(() => globalThis.profile("a"));
      await expect(trigger).toBeEnabled();
      await expect(page.locator("dialog")).toHaveCount(0);
      expect(errors).toEqual([]);
    });
  });
}
