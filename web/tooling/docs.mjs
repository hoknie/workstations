import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { parsers } from "prettier/plugins/markdown";

const schema = "assets/workspace.schema.json";
const workspaces = ["config/config.yaml", "config/config.example.yaml"];

function headingText(node) {
  return (
    node.children?.map(headingText).join("") ?? node.value ?? node.alt ?? ""
  );
}

function markdown(text) {
  const anchors = new Set();
  const links = [];
  function visit(node) {
    if (node.type === "heading") {
      const base = headingText(node)
        .toLowerCase()
        .replace(/[^\p{L}\p{N}_ -]/gu, "")
        .replaceAll(" ", "-");
      let slug = base;
      for (let n = 1; anchors.has(slug); n++) slug = base + "-" + n;
      anchors.add(slug);
    }
    if (["link", "image", "definition"].includes(node.type)) {
      links.push({ url: node.url, line: node.position.start.line });
    }
    node.children?.forEach(visit);
  }
  visit(parsers.markdown.parse(text));
  return { anchors, links };
}

export function checkDocs(root, files) {
  const errors = [];
  const documents = new Map();
  for (const file of new Set([...files, ...workspaces])) {
    const path = join(root, file);
    if (!existsSync(path)) {
      if (workspaces.includes(file))
        errors.push(file + ": missing workspace configuration");
      continue;
    }
    const text = readFileSync(path, "utf8");
    if (/\.md$/i.test(file)) {
      documents.set(path, markdown(text));
      continue;
    }
    const directives = text.split(/\r?\n/).flatMap((line, i) => {
      const match = line.match(
        /^\s*#\s*yaml-language-server:\s*\$schema\s*=\s*(.*?)\s*$/,
      );
      return match ? [{ url: match[1], line: i + 1 }] : [];
    });
    const workspace = workspaces.includes(file);
    if (workspace && !directives.length)
      errors.push(file + ":1: missing yaml-language-server $schema directive");
    for (const { url, line } of directives) {
      if (!workspace && /^https?:\/\//i.test(url)) continue;
      const target = resolve(dirname(path), url);
      if (workspace && (!url || target !== join(root, schema))) {
        errors.push(
          file +
            ":" +
            line +
            ": expected $schema=" +
            relative(dirname(path), join(root, schema)) +
            ", found " +
            url,
        );
      } else if (!statSync(target, { throwIfNoEntry: false })?.isFile()) {
        errors.push(file + ":" + line + ": missing schema " + url);
      }
    }
  }
  for (const [path, { links }] of documents) {
    for (const { url, line } of links) {
      if (/^(?:[a-z][a-z\d+.-]*:|\/\/)/i.test(url)) continue;
      const report = (reason) =>
        errors.push(
          relative(root, path) + ":" + line + ": " + reason + " " + url,
        );
      let name, anchor;
      try {
        const [location, hash = ""] = url.split("#");
        name = decodeURIComponent(location.split("?")[0]);
        anchor = decodeURIComponent(hash);
      } catch {
        report("invalid URL");
        continue;
      }
      const target = name ? resolve(dirname(path), name) : path;
      if (target !== root && !target.startsWith(root + sep)) {
        report("path outside repository");
      } else if (!existsSync(target)) {
        report("missing link target");
      } else if (
        anchor &&
        documents.has(target) &&
        !documents.get(target).anchors.has(anchor)
      ) {
        report("unknown heading");
      }
    }
  }
  return errors;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("../../", import.meta.url));
  const files = execFileSync(
    "git",
    [
      "ls-files",
      "--cached",
      "--others",
      "--exclude-standard",
      "-z",
      "*.md",
      "*.yaml",
      "*.yml",
    ],
    { cwd: root, encoding: "utf8" },
  )
    .split("\0")
    .filter(Boolean);
  const errors = checkDocs(resolve(root), files);
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exitCode = 1;
  } else console.log("Documentation links and YAML schema paths OK");
}
