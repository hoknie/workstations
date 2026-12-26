import { expect } from "playwright/test";

export async function expectCentered(page) {
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  const { width, height } = page.viewportSize();
  const box = await dialog.boundingBox();
  expect(box.x).toBeGreaterThan(0);
  expect(box.y).toBeGreaterThan(0);
  expect(Math.abs(2 * box.x + box.width - width)).toBeLessThan(2);
  expect(Math.abs(2 * box.y + box.height - height)).toBeLessThan(2);
}
