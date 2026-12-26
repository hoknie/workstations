import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "playwright/test";

for (const app of ["portal", "ui"]) {
  test(
    app + " trusts paired browsers across restarts and rejects reused codes",
    async ({ page, browser, request }) => {
      const home = mkdtempSync("/tmp/ws-browser-");
      const cli = (...args) =>
        execFileSync(process.env.WS_TEST_BIN, [app, ...args], {
          cwd: home,
          env: {
            ...process.env,
            HOME: home,
            XDG_CONFIG_HOME: join(home, ".config"),
          },
          encoding: "utf8",
          timeout: 12000,
          stdio: ["ignore", "pipe", "pipe"],
        }).trim();
      const workspace =
        "version: 1\nscopes:\n  default: test\n  registry:\n    test: {type: local, read_only: false}\nservices:\n  sample: {name: Isolated, control: {local: {run: 'true'}}}\n";
      writeFileSync(join(home, "workspace.yaml"), workspace);
      const fresh = await browser.newContext();
      try {
        const output = cli("process", "start", "--port", "0");
        const url = new URL(output.match(/http:\/\/127\.0\.0\.1:\d+\//)[0]);
        const login = (p) => p.getByLabel("One-time code");
        const content = (p) =>
          app === "portal"
            ? p.locator("#portal-nav .brand")
            : p.locator("[data-resource]").first();
        for (const origin of [null, "http://example.invalid"]) {
          const response = await request.post(
            url.origin + "/browser/challenge",
            { headers: origin ? { Origin: origin } : {} },
          );
          expect(response.status()).toBe(403);
        }
        await page.goto(url.href);
        await expect(login(page)).toBeVisible();
        expect((await login(page).boundingBox()).height).toBeGreaterThanOrEqual(
          44,
        );
        const code = cli("browser", "pair");
        expect(code).toMatch(/^[A-F0-9]{12}$/);
        await login(page).fill("0000");
        await login(page).press("Enter");
        await expect(page.getByRole("alert")).toBeVisible();
        await login(page).fill(code.toLowerCase().match(/.{4}/g).join(" "));
        await login(page).press("Enter");
        await expect(content(page)).toBeVisible();
        const other = await fresh.newPage();
        await other.goto(url.href + "#pair=" + code);
        await expect(other.getByRole("alert")).toBeVisible();
        await expect(content(other)).toHaveCount(0);
        await other.goto(url.href + "#pair=" + cli("browser", "pair"));
        await expect(content(other)).toBeVisible();
        await expect(other).toHaveURL(url.href);
        await other.close();
        const next = await page.context().newPage();
        await page.close();
        cli("process", "restart", "--port", url.port);
        await next.goto(url.href);
        await expect(content(next)).toBeVisible();
        expect(
          await next.evaluate(
            () =>
              sessionStorage.getItem("portal.token") ||
              sessionStorage.getItem("key"),
          ),
        ).toBeNull();
        if (app === "portal") {
          await next.goto(url.origin + "/settings/profile");
          await next.getByRole("button", { name: "Sign out" }).click();
          await expect(login(next)).toBeVisible();
          await next.reload();
          await expect(login(next)).toBeVisible();
        }
        if (app === "ui") {
          cli("stop");
          writeFileSync(join(home, "second.yaml"), workspace);
          cli("start", "-c", join(home, "second.yaml"), "--port", url.port);
          try {
            await next.reload();
            await expect(login(next)).toBeVisible();
          } finally {
            cli("-c", join(home, "second.yaml"), "stop");
          }
        }
      } finally {
        await fresh.close();
        cli("stop");
        rmSync(home, { recursive: true, force: true });
      }
    },
  );
}
