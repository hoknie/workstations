import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { ESLint } from "eslint";

const eslint = new ESLint({
  cwd: fileURLToPath(new URL("../", import.meta.url)),
});
async function check(code) {
  const [result] = await eslint.lintText(code, {
    filePath: "src/app/App/App.jsx",
  });
  assert.equal(result.fatalErrorCount, 0, result.messages[0]?.message);
  return result.messages.filter((m) => m.ruleId === "workstation/ui-text");
}

test("visible strings cannot bypass translation in JSX, accessibility labels or dialogs", async () => {
  for (const code of [
    "<button>Start now</button>",
    '<button>{"Start"}</button>',
    '<p>{ready ? t("state.done") : "Waiting"}</p>',
    '<p>{ready && "Ready"}</p>',
    "<span>{`Stop ${resource}`}</span>",
    'const hint="Missing"; <Drawer title={hint}/>',
    '<input placeholder="Search"/>',
    '<input type="submit" value="Apply"/>',
    '<img alt="Preview"/>',
    '<button aria-label={"Open " + name}/>',
    '<div title="\\u041e\\u043a"/>',
    'confirm("Continue?")',
    'window.alert("Error")',
    'document.title="My page"',
  ]) {
    const errors = await check(code);
    assert.equal(errors[0]?.messageId, "hardcoded", code);
  }
});

test("missing translations report each language even when all catalogs lack a key", async () => {
  for (const code of [
    "t('New key')",
    't("")',
    "t(`New key`)",
    't(active ? "state.done" : "New key")',
    'translate(lang,"New key")',
    'setNotice("New key")',
    'const label="New key"; t(label)',
  ]) {
    const errors = await check(code);
    assert.equal(errors.length, 4, code);
    for (const lang of ["en", "es", "ru", "zh"])
      assert.ok(
        errors.some((e) => e.message.includes(lang + " translation")),
        code,
      );
  }
  assert.equal((await check("t(`Stop ${name}`)"))[0].messageId, "dynamic");
});

test("translations, identifiers, technical names and raw output remain valid", async () => {
  assert.deepEqual(
    await check(`
 const title=t("common.environment") + " - " + row.name;
 <button className="start" title={title} aria-label={t("common.start")} onClick={()=>run("up")}>
 {ready ? t("state.done") : t("state.error")} - {row.name} <code>{output}</code> API
 </button>;
 window.prompt(t("resources.copyTheAddress"), address);
 `),
    [],
  );
});

test("shared UI controls use common labels or accept feature text from callers", () => {
  const root = new URL("../src/ui/", import.meta.url);
  for (const path of readdirSync(root, { recursive: true })) {
    if (!path.endsWith(".jsx")) continue;
    const source = readFileSync(new URL(path, root), "utf8");
    assert.doesNotMatch(
      source,
      /\bt\(["'](?:portal|sharing|resources)\./,
      path,
    );
  }
});
