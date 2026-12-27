import { isMap } from "yaml";

import { t } from "#i18n";

export const parallelOperations = Object.freeze({ default: 8, max: 32 });

// Explain a rejected document without echoing settings values or server internals.
export function portalConfigIssue(doc, fields) {
  if (!isMap(doc.contents) || doc.get("version") !== 1)
    return t("portal.configVersion");
  const editable = new Set([
    "version",
    "notifications",
    ...fields.map((key) => key.split(".")[0]),
  ]);
  for (const { key } of doc.contents.items) {
    if (!editable.has(key?.value))
      return t("portal.unsupportedField", { field: String(key) });
  }
  if (doc.has("organization") && typeof doc.get("organization") !== "string")
    return t("portal.enterTheOrganizationNameAsText");
  const limit = doc.get("max_parallel_operations");
  if (
    doc.has("max_parallel_operations") &&
    (!Number.isInteger(limit) || limit < 1 || limit > parallelOperations.max)
  )
    return t("portal.parallelOperationsInvalid", {
      field: "max_parallel_operations",
      max: parallelOperations.max,
    });
  for (const name of ["intervals", "notifications"]) {
    if (doc.has(name) && !isMap(doc.get(name, true)))
      return t("portal.configFieldType", { field: name });
  }
  for (const { key, value } of doc.get("intervals", true)?.items || []) {
    const field = "intervals." + String(key);
    if (!fields.includes(field)) return t("portal.unsupportedField", { field });
    const seconds = value?.value;
    if (!Number.isInteger(seconds) || seconds < 1 || seconds > 86400)
      return t("portal.configInterval", { field });
  }
  return t("portal.configInvalid");
}

export function configurationDiff(base, value) {
  const before = base.split("\n"),
    after = value.split("\n");
  return Array.from(
    { length: Math.max(before.length, after.length) },
    (_, i) =>
      before[i] === after[i]
        ? []
        : [
            before[i] != null ? "- " + before[i] : null,
            after[i] != null ? "+ " + after[i] : null,
          ],
  )
    .flat()
    .filter(Boolean)
    .join("\n");
}
