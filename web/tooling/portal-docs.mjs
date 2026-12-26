import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const assets = new URL("../../assets/", import.meta.url);
const html = new URL("portal.docs.html", assets);

export function renderPortalDocs() {
  const spec = JSON.parse(
    readFileSync(new URL("portal.openapi.json", assets), "utf8"),
  );
  const rows = [];
  for (const [path, methods] of Object.entries(spec.paths)) {
    const escaped = path
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;");
    for (const method of Object.keys(methods)) {
      if (!/^(get|put|post|delete|options|head|patch|trace)$/.test(method))
        continue;
      rows.push(
        "    <li><b>" +
          method.toUpperCase() +
          "</b> <code>" +
          escaped +
          "</code></li>",
      );
    }
  }
  return readFileSync(html, "utf8").replace(
    /<ul>[^]*?<\/ul>/,
    () => "<ul>\n" + rows.join("\n") + "\n  </ul>",
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url))
  writeFileSync(html, renderPortalDocs());
