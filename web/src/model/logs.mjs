const escapeSequence =
  // eslint-disable-next-line no-control-regex -- Strip ANSI control sequences from process logs.
  /\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|(?:\x1b\[|\x9b)[0-?]*[ -/]*[@-~]/g;
const timestamp =
  /^(?:\d{4}-\d{2}-\d{2}[ T])?\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d\d:?\d\d)?(?=\s|$)/;
const severity =
  /^\[?(TRACE|DEBUG|INFO|NOTICE|WARN(?:ING)?|ERROR|FATAL|PANIC)\]?(?=[:\s]|$):?\s*/i;

export function cleanOutput(text) {
  return (text ?? "").replace(escapeSequence, "").replace(/\r\n?/g, "\n");
}

function structured(value) {
  if (!value.startsWith("{")) return null;
  try {
    const entry = JSON.parse(value);
    const { timestamp, time, level, msg, message, fields, ...rest } = entry;
    const body = message ?? msg ?? fields?.message;
    if (typeof body !== "string") return null;
    if (fields && typeof fields === "object" && !Array.isArray(fields)) {
      const extra = { ...fields };
      if (body === fields.message) delete extra.message;
      if (Object.keys(extra).length) rest.fields = extra;
    } else if (fields !== undefined) rest.fields = fields;
    if (timestamp !== undefined && time !== undefined) rest.time = time;
    if (message !== undefined && msg !== undefined) rest.msg = msg;
    const stamp = timestamp ?? time;
    const label = typeof level === "string" ? level.toUpperCase() : "";
    if (level !== undefined && !label) rest.level = level;
    if (stamp !== undefined && typeof stamp !== "string")
      rest.timestamp = stamp;
    return {
      time: typeof stamp === "string" ? stamp : "",
      level: label,
      message: body,
      details: Object.keys(rest).length ? JSON.stringify(rest, null, 2) : "",
    };
  } catch {
    return null;
  }
}

export function parseLogs(text) {
  const clean = cleanOutput(text).replace(/\n$/, "");
  if (!clean) return [];
  return clean.split("\n").map((raw, index) => {
    const prefix = raw.match(/^([\w.:-]+)\s+\| ?/);
    const row = { raw, number: index + 1, source: prefix?.[1] ?? "" };
    const line = raw.slice(prefix?.[0].length ?? 0);
    const json = structured(line.trimStart());
    if (json) return { ...row, ...json };
    const time = line.match(timestamp)?.[0] ?? "";
    const body = time ? line.slice(time.length).trimStart() : line;
    const match = body.match(severity);
    return {
      ...row,
      time,
      level: match?.[1].toUpperCase() ?? "",
      message: body.slice(match?.[0].length ?? 0),
    };
  });
}

// Keep the live watch at 100 lines even when the user has loaded older pages.
export function liveLogs(previous, page) {
  const output = page.output || "";
  const fresh = { output, hasMore: page.has_more, pages: 0 };
  if (!previous.pages || !output) return fresh;
  const tail = previous.output.split("\n").slice(-101, -1);
  const next = output.split("\n").slice(0, -1);
  for (let n = Math.min(tail.length, next.length); n > 0; n--) {
    if (
      next.slice(0, n).every((line, i) => line === tail[tail.length - n + i])
    ) {
      const extra = next.slice(n);
      return {
        output: previous.output + (extra.length ? extra.join("\n") + "\n" : ""),
        hasMore:
          previous.hasMore &&
          previous.output.split("\n").length + extra.length <= 65536,
        pages: previous.pages,
      };
    }
  }
  // Rotation or a gap larger than the subscription window.
  return fresh;
}
export function prependLogs(previous, page) {
  if (page.boundary !== previous.output.split("\n", 1)[0]) return null;
  return {
    output: page.output + previous.output,
    hasMore: page.has_more,
    pages: (previous.pages || 0) + 1,
  };
}
