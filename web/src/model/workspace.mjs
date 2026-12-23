import { locale } from "#i18n";

export const groups = { app: "Services", docker: "Infrastructure" };
export const methods = {
  local: "Process",
  compose: "Compose",
  command: "Command",
  api: "API",
};
export const can = (s, action) => s.allowed?.includes(action) === true;
export const mutable = (s) =>
  s.control !== "api" && ["up", "stop", "restart"].some((a) => can(s, a));

function tagRegistry(data, kind) {
  return data.tags?.[kind === "app" ? "services" : "infrastructure"] || {};
}

export function rowTags(data, row) {
  const tags = tagRegistry(data, row.kind);
  return [...new Set(row.tags)].filter(
    (tag) => tags[tag.split(":")[0]]?.visible !== false,
  );
}

export function tagMenu(data, kind) {
  const rows = data.services.filter((s) => s.kind === kind);
  const tags = tagRegistry(data, kind);
  const entries = new Map();
  for (const row of rows) {
    for (const id of new Set(row.tags.map((t) => t.split(":")[0]))) {
      const meta = Object.hasOwn(tags, id) ? tags[id] : null;
      if (meta?.visible === false) continue;
      const entry = entries.get(id) || {
        id,
        name: meta?.name || id,
        icon: meta?.icon,
        order: meta?.order ?? Number.MAX_SAFE_INTEGER,
        count: 0,
      };
      entry.count++;
      entries.set(id, entry);
    }
  }
  return [...entries.values()].sort(
    (a, b) => a.order - b.order || a.name.localeCompare(b.name, locale),
  );
}

export function matchesResource(row, { kind, tag, tags = [], scope, query }) {
  if ((kind && row.kind !== kind) || (scope && row.scope !== scope))
    return false;
  if (tags.length && !tags.some((id) => row.tags.includes(id))) return false;
  if (tag && !row.tags.some((t) => t.split(":")[0] === tag)) return false;
  const term = query.trim().toLowerCase();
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
