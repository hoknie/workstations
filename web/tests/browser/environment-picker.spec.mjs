import { expect, test } from "playwright/test";

import { manyEnvironments, withStack } from "./stack.mjs";

for (const width of [390, 652, 1280]) {
  test(
    "search 30 environments in list, filter and resource details at " + width,
    async ({ page }) => {
      await withStack(manyEnvironments, null, async ({ address }) => {
        await page.setViewportSize({ width, height: 854 });
        await page.goto(address);
        const search = page.getByRole("combobox", {
          name: "Search by environment name or ID",
        });
        const options = page.locator(".pickerMenu [role=option]");
        const web = page.locator('[data-resource="web"]');
        await expect(web).toBeVisible();
        async function pick(trigger, id) {
          await trigger.click();
          await expect(search).toBeFocused();
          await expect(options).toHaveCount(31);
          await search.fill(" gION 29 ");
          await expect(options).toHaveCount(2);
          await search.fill("ZONE-" + id);
          await expect(options).toHaveCount(1);
          await search.press("Enter");
          await expect(trigger).toHaveJSProperty("value", "zone-" + id);
        }
        const filters = page.locator("nav .mobile");
        if (await filters.isVisible()) await filters.click();
        const filter = page.locator(".navbody .pickerTrigger");
        await pick(filter, 27);
        await expect(page.locator("[data-resource]")).toHaveCount(1);
        await expect(web).toBeVisible();
        if (await filters.isVisible()) await filters.click();
        await filter.click();
        await page.locator('.navbody [data-id=""]').click();
        await expect(page.locator("[data-resource]")).toHaveCount(2);

        const trigger = page.locator(".environmentChoices .pickerTrigger");
        const apply = page.locator(".binding .primary");
        await web.locator(".target").click();
        await trigger.click();
        await search.fill("missing");
        await expect(page.locator(".pickerMenu")).toContainText("No matches");
        await search.press("Escape");
        await expect(apply).toBeDisabled();
        await pick(trigger, 29);
        await expect(web.locator(".target")).toContainText("Region 27");
        await apply.click();
        await expect(web.locator(".target")).toContainText("Region 29");
        await page.locator(".drawerTitle button").click();
        await web.locator(".name").click();
        await page.locator(".environmentButton").click();
        await expect(trigger).toHaveJSProperty("value", "zone-29");
        await pick(trigger, 28);
        await apply.click();
        await expect(page.locator(".binding [role=status]")).toHaveText(
          "Binding applied",
        );
        await page.reload();
        await page.locator(".environmentButton").click();
        await expect(trigger).toHaveJSProperty("value", "zone-28");
      });
    },
  );
}
