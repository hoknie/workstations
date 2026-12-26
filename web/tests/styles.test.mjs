import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const root = new URL("../src/", import.meta.url);
const read = (file) =>
  readFileSync(new URL(file, root), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const tokens = "ui/styles/tokens.css";
const declarations = (source) =>
  new Set([...source.matchAll(/(--[\w-]+)\s*:/g)].map((match) => match[1]));

test("both dashboards load UI kit styles without Portal-specific selectors", () => {
  const { scripts } = JSON.parse(
    readFileSync(new URL("../package.json", root), "utf8"),
  );
  const entry = "ui/styles/global.mjs";
  assert.equal(scripts.build.split("--inject:src/" + entry).length - 1, 2);
  for (const [, file] of read(entry).matchAll(/import "\.\/(.+\.css)"/g)) {
    assert.doesNotMatch(read("ui/styles/" + file), /\.pt-/, file);
  }
});

test("shared CSS properties load first and dashboard references resolve", () => {
  assert.match(
    read("ui/styles/global.mjs"),
    /^\s*import ["']\.\/tokens\.css["']/,
  );
  const shared = declarations(read(tokens));
  for (const file of readdirSync(root, { recursive: true })) {
    if (!/\.(css|jsx)$/.test(file)) continue;
    const source = read(file);
    const local = declarations(source);
    for (const [, name, delimiter] of source.matchAll(
      /var\(\s*(--[\w-]+)\s*([,)])/g,
    )) {
      assert.ok(
        shared.has(name) || local.has(name) || delimiter === ",",
        file + " references " + name,
      );
    }
    if (!file.endsWith(".css") || file === tokens) continue;
    assert.doesNotMatch(
      source,
      /#[\da-f]{3,8}\b|\b(?:rgba?|hsla?|oklch)\(/i,
      file,
    );
    assert.doesNotMatch(
      source,
      /^\s*(?:gap|padding|margin|font-size|border-radius)(?:-[\w-]+)?\s*:[^;{}]*\dpx/m,
      file,
    );
  }
});

for (const theme of ["light", "dark"]) {
  test(theme + " theme text keeps at least 4.5:1 contrast", () => {
    const colors = new Map();
    for (const [, name, light, dark] of read(tokens).matchAll(
      /--([\w-]+):\s*(?:light-dark\()?#([\da-f]{3}|[\da-f]{6})(?:,\s*#([\da-f]{3}|[\da-f]{6})\))?;/gi,
    )) {
      const hex = theme === "dark" && dark ? dark : light;
      const rgb = hex.length === 3 ? hex.replace(/./g, "$&$&") : hex;
      const [r, g, b] = rgb.match(/../g).map((part) => {
        const v = parseInt(part, 16) / 255;
        return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
      });
      colors.set(name, 0.2126 * r + 0.7152 * g + 0.0722 * b);
    }

    function check(text, background) {
      const a = colors.get(text);
      const b = colors.get(background);
      const contrast = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      assert.ok(
        contrast >= 4.5,
        theme +
          ": " +
          text +
          " on " +
          background +
          " has contrast " +
          contrast.toFixed(2),
      );
    }

    for (const surface of [
      "canvas",
      "surface",
      "surface-muted",
      "surface-hover",
      "surface-subtle",
    ]) {
      for (const text of [
        "ink",
        "secondary",
        "sub",
        "separator",
        "disabled-ink",
        "accent",
      ])
        check(text, surface);
    }
    for (const state of ["danger", "success", "warning", "alert", "infra"])
      check(state, state + "-bg");
    check("sub", "neutral-bg");
    check("secondary", "neutral-bg");
    check("info-muted", "accent-subtle");
    for (const text of ["sub", "accent", "info", "disabled-ink"])
      check(text, "pale");
    check("disabled-ink", "disabled-bg");
    for (const background of [
      "primary",
      "accent-hover",
      "danger-solid",
      "danger-hover",
    ])
      check("on-solid", background);
    for (const text of [
      "log-ink",
      "log-time",
      "log-number",
      "log-success",
      "log-warning",
      "log-error",
    ])
      check(text, "log-bg");
  });
}
