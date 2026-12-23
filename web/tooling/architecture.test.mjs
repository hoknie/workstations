import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const root = new URL("../../", import.meta.url);
const files = [
  "assets/build.rs",
  ...["src", "tests"].flatMap((folder) =>
    readdirSync(new URL(folder, root), { recursive: true })
      .filter((name) => name.endsWith(".rs"))
      .map((name) => folder + "/" + name),
  ),
];
test("Rust modules keep a single owner and declarative roots", () => {
  const violations = [];
  for (const name of files) {
    const source = readFileSync(new URL(name, root), "utf8").trimEnd();
    const report = (reason) => violations.push(name + " - " + reason);
    if (source.split("\n").length > 300) report("split by responsibility");
    // Check top-level items in rustfmt output. Nested test helpers are local.
    const items = source.replace(/^pub(?:\([^)]*\))? /gm, "");
    const types = items.match(/^(?:struct|enum|trait) \w+/gm) ?? [];
    const functions = /^(?:async )?fn /m.test(items);
    const implementations = /^impl(?:<| )/m.test(items);
    if (types.length > 1) report("multiple type declarations");
    if ((types.length || implementations) && functions)
      report("move free functions to a sibling module");
    if (
      /\/(mod|lib)\.rs$/.test(name) &&
      (types.length ||
        functions ||
        implementations ||
        /^(?:const|static|type|macro_rules!)\b/m.test(items))
    )
      report("keep only module declarations and re-exports");
  }
  assert.deepEqual(violations, []);
});
