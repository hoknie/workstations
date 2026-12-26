import assert from "node:assert/strict";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { checkDocs } from "./docs.mjs";
import { renderPortalDocs } from "./portal-docs.mjs";

test("offline Portal documentation matches the OpenAPI paths", () => {
  const page = readFileSync(
    new URL("../../assets/portal.docs.html", import.meta.url),
    "utf8",
  );
  assert.match(page, /<li><b>GET<\/b>/);
  assert.equal(
    page,
    renderPortalDocs(),
    "Run node web/tooling/portal-docs.mjs",
  );
});

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), "workstation-docs-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const dir of ["docs", "config", "assets"]) mkdirSync(join(root, dir));
  const write = (file, text) => writeFileSync(join(root, file), text);
  write("assets/workspace.schema.json", "{}");
  for (const file of ["config/config.yaml", "config/config.example.yaml"])
    write(
      file,
      "# yaml-language-server: $schema=../assets/workspace.schema.json\n",
    );
  write("docs/guide.md", "# Hello **World**!\n\n## Setup\n\n## Setup\n");
  const check = () =>
    checkDocs(root, ["README.md", "docs/guide.md", "docs/example.yml"]);
  return { root, write, check };
}

test("documentation resolves Markdown links, images, references and headings offline", (t) => {
  const { write, check } = fixture(t);
  write("docs/a b.png", "");
  write(
    "docs/example.yml",
    "# yaml-language-server: $schema=../assets/workspace.schema.json",
  );
  write(
    "README.md",
    [
      "# Start",
      "[here](#start) [guide](docs/guide.md#hello-world) [second](docs/guide.md#setup-1)",
      "![image](docs/a%20b.png) [external](https://example.invalid) [guide][g]",
      "",
      "[g]: docs/guide.md",
      "",
      "`[ignore](gone)`",
      "~~~",
      "[ignore](gone)",
      "~~~",
    ].join("\n"),
  );
  assert.deepEqual(check(), []);
});
test("broken paths, renamed headings and stale schema directives report their locations", (t) => {
  const { write, check } = fixture(t);
  write(
    "README.md",
    "[guide](docs/guide.md#removed)\n![image](gone.png)\n\n[old]: moved.md",
  );
  write("config/config.yaml", "# yaml-language-server: $schema=../README.md");
  write("config/config.example.yaml", "version: 1");
  write("docs/example.yml", "# yaml-language-server: $schema=../gone.json");
  const errors = check().join("\n");
  for (const expected of [
    "docs/example.yml:1: missing schema",
    "README.md:1: unknown heading",
    "README.md:2: missing link target",
    "README.md:4: missing link target",
    "config/config.yaml:1: expected $schema",
    "config/config.example.yaml:1: missing",
  ])
    assert.ok(errors.includes(expected), errors);
});
test("a removed schema breaks both workspace references", (t) => {
  const { root, check } = fixture(t);
  rmSync(join(root, "assets/workspace.schema.json"));
  const errors = check();
  assert.equal(errors.length, 2);
  for (const error of errors) assert.match(error, /missing schema/);
});
