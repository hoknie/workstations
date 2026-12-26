import { locale, t } from "#i18n";

import { Op } from "#model/operations";
import { Control, ResourceGroup, ResourceKind } from "#model/resources";

export const groups = {
  [ResourceKind.App]: "map.services",
  [ResourceKind.Docker]: "map.infrastructure",
};
export const methods = {
  [Control.Local]: "resources.process",
  [Control.Compose]: "Compose",
  [Control.Command]: "common.command",
  [Control.Api]: "API",
};
export const environmentName = (data, id) =>
  data?.scopes?.find((s) => s.id === id)?.name || id;
export const profileName = (data, id) =>
  data?.profiles?.find((p) => p.id === id)?.name || id || t("common.default");
export const can = (s, action) => s.allowed?.includes(action) === true;
export const mutable = (s) =>
  s.control !== Control.Api &&
  [Op.Up, Op.Stop, Op.Restart].some((a) => can(s, a));

function tagRegistry(data, kind) {
  return {
    ...data.tags?.[
      kind === ResourceKind.App
        ? ResourceGroup.Services
        : ResourceGroup.Infrastructure
    ],
    ...data.tags?.groups,
  };
}

export function tagInfo(data, kind, tag) {
  const id = tag.split(":")[0];
  const meta = tagRegistry(data, kind)[id];
  return {
    name: (meta?.name || id) + tag.slice(id.length),
    color: meta?.color,
  };
}

export function rowTags(data, row) {
  const tags = tagRegistry(data, row.kind);
  return [...new Set(row.tags)].filter(
    (tag) => tags[tag.split(":")[0]]?.visible !== false,
  );
}

export function tagMenu(data, kind) {
  const rows = data.services.filter((s) => !kind || s.kind === kind);
  const tags = tagRegistry(data, kind);
  const shared = data.tags?.groups || {};
  const counts = new Map();
  if (!kind) {
    for (const id of Object.keys(shared)) counts.set(id, 0);
  }
  for (const row of rows) {
    for (const id of new Set(row.tags.map((t) => t.split(":")[0]))) {
      if (Object.hasOwn(shared, id) !== !kind) continue;
      counts.set(id, (counts.get(id) || 0) + 1);
    }
  }
  const entries = [];
  for (const [id, count] of counts) {
    const meta = Object.hasOwn(tags, id) ? tags[id] : null;
    if (meta?.visible === false) continue;
    entries.push({
      id,
      name: meta?.name || id,
      icon: meta?.icon,
      color: meta?.color,
      order: meta?.order ?? Number.MAX_SAFE_INTEGER,
      count,
    });
  }
  return entries.sort(
    (a, b) => a.order - b.order || a.name.localeCompare(b.name, locale),
  );
}

export function filterChoices(data) {
  const options = tagMenu(data).map((item) => ({
    ...item,
    key: "group:" + item.id,
  }));
  for (const kind of Object.keys(groups)) {
    const rows = data.services.filter((row) => row.kind === kind);
    if (!rows.length) continue;
    options.push({ key: "kind:" + kind, kind, count: rows.length });
    for (const item of tagMenu(data, kind))
      options.push({ ...item, kind, key: kind + ":" + item.id });
  }
  return options;
}

export function matchesResource(
  row,
  { kind, tag, tags = [], scope, query, picks = [] },
) {
  const groups = picks.filter((key) => key.startsWith("group:"));
  const resources = picks.filter((key) => !key.startsWith("group:"));
  const ids = row.tags.map((tag) => tag.split(":")[0]);
  if (groups.length && !ids.some((id) => groups.includes("group:" + id)))
    return false;
  if (
    resources.length &&
    !resources.includes("kind:" + row.kind) &&
    !ids.some((id) => resources.includes(row.kind + ":" + id))
  )
    return false;
  if ((kind && row.kind !== kind) || (scope && row.scope !== scope))
    return false;
  if (tags.length && !tags.some((id) => row.tags.includes(id))) return false;
  if (tag && !row.tags.some((t) => t.split(":")[0] === tag)) return false;
  const term = query.trim().toLowerCase();
  if (!term) return true;
  return [
    row.name,
    row.title,
    row.scope,
    row.control,
    row.connection,
    row.ssh && "SSH",
    ...(row.compose_services || []),
    ...row.tags,
    ...row.ports,
    ...Object.values(row.endpoints || {}),
  ].some((value) => value && String(value).toLowerCase().includes(term));
}

export function webUrl(value) {
  if (
    typeof value !== "string" ||
    !/^https?:\/\//i.test(value) ||
    value.includes("${")
  )
    return null;
  try {
    const url = new URL(value);
    return url.username || url.password ? null : url.href;
  } catch {
    return null;
  }
}

// Filter the same text that can be displayed and copied. A missing key in
// the local response is masked even if an earlier snapshot had a value.
export function filterLaunchVariables(entries, values, revealed, query) {
  const needle = query.trim().toLowerCase();
  return entries.flatMap(([name, { value, source }]) => {
    const masked = values ? !Object.hasOwn(values, name) : value == null;
    const selected = revealed?.key === name;
    const visible = values ? values[name] : value;
    const display = selected ? revealed.value : masked ? null : visible;
    if (
      !name.toLowerCase().includes(needle) &&
      !display?.toLowerCase().includes(needle)
    )
      return [];
    return [{ name, source, masked, selected, display }];
  });
}

// A temporary reveal permits individual copying only.
export function formatDotenv(matches) {
  return matches
    .filter(({ masked, display }) => !masked && display != null)
    .map(({ name, display }) => {
      if (/^[A-Za-z0-9_./:@%+,=-]*$/.test(display)) return name + "=" + display;
      const escaped = display
        .replace(/[\\"$]/g, "\\$&")
        .replace(/\r\n?|\n/g, "\\n");
      return name + '="' + escaped + '"';
    })
    .join("\n");
}
