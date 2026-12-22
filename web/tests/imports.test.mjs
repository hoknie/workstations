import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { ESLint } from "eslint";
import { format, resolveConfig } from "prettier";

const cwd = fileURLToPath(new URL("../", import.meta.url));
const filePath = "src/app/App/App.jsx";

test("autofix groups imports, shortens paths and preserves the CSS cascade", async () => {
  const eslint = new ESLint({ cwd, fix: true });
  const [result] = await eslint.lintText(
    `import "./App.css";
import { can } from "#model/workspace.mjs";
import { Select } from "#ui/Select";
import "#app/styles/shared.css";
import { useActivity } from "../../hooks/useActivity.mjs";
import { Drawer } from "#ui/Drawer/Drawer.jsx";
import { Filter } from "lucide-react";
import React from "react";
import "@xyflow/react/dist/style.css";
import "#app/styles/base.css";
export { Drawer, Filter, Select, can, useActivity }
`,
    { filePath },
  );
  assert.deepEqual(result.messages, []);
  const filepath = cwd + filePath;
  const output = await format(result.output, {
    ...(await resolveConfig(filepath)),
    filepath,
  });
  assert.equal(
    output,
    `import React from "react";
import { Filter } from "lucide-react";

import { Drawer } from "#ui/Drawer";
import { Select } from "#ui/Select";

import { useActivity } from "#hooks/useActivity";

import { can } from "#model/workspace";

import "@xyflow/react/dist/style.css";
import "#app/styles/shared.css";
import "#app/styles/base.css";
import "./App.css";

export { Drawer, Filter, Select, can, useActivity };
`,
  );
  const [again] = await eslint.lintText(output, { filePath });
  assert.equal(again.output, undefined);
  assert.deepEqual(again.messages, []);
});

test("autofix leaves unknown aliases for the developer to resolve", async () => {
  const eslint = new ESLint({ cwd, fix: true });
  const [result] = await eslint.lintText(
    'export { Missing } from "#ui/Missing";\n',
    { filePath },
  );
  assert.equal(result.output, undefined);
  assert.equal(result.messages[0].ruleId, "workstation/import-paths");
});
