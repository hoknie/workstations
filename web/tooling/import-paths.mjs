import { existsSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const src = fileURLToPath(new URL("../src/", import.meta.url));

function canonicalPath(specifier, directory) {
  let path = specifier;
  if (path.startsWith(".")) {
    const target = resolve(directory, path);
    if (dirname(target) === directory) return path;
    const fromRoot = relative(src, target);
    if (fromRoot.startsWith("..")) return null;
    path = "#" + fromRoot;
  }
  return path
    .replace(/\.(jsx|mjs)$/, "")
    .replace(/\/([^/]+)\/\1$/, "/$1")
    .replace(/^#i18n\/locale$/, "#i18n");
}

export default {
  meta: { type: "suggestion", fixable: "code", schema: [] },
  create(context) {
    const directory = dirname(context.filename);
    function check({ source }) {
      if (!source || !/^[.#]/.test(source.value)) return;
      const path = canonicalPath(source.value, directory);
      if (path?.startsWith(".")) return;

      // Only offer a rewrite when the package imports map resolves the target.
      let target;
      try {
        if (path) target = fileURLToPath(import.meta.resolve(path));
      } catch (error) {
        if (
          ![
            "ERR_PACKAGE_IMPORT_NOT_DEFINED",
            "ERR_INVALID_MODULE_SPECIFIER",
            "ERR_INVALID_PACKAGE_TARGET",
          ].includes(error.code)
        )
          throw error;
      }
      if (!target || !existsSync(target)) {
        context.report({
          node: source,
          message:
            "Use a defined dashboard alias pointing to an existing file.",
        });
      } else if (source.value !== path) {
        context.report({
          node: source,
          message: "Use {{path}} for this import.",
          data: { path },
          fix: (fixer) => fixer.replaceText(source, JSON.stringify(path)),
        });
      }
    }
    return {
      ImportDeclaration: check,
      ExportNamedDeclaration: check,
      ExportAllDeclaration: check,
    };
  },
};
