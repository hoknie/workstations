const escapeSequence =
  // eslint-disable-next-line no-control-regex -- Strip ANSI control sequences from process logs.
  /\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|(?:\x1b\[|\x9b)[0-?]*[ -/]*[@-~]/g;
const capture = /^\[ws (\d\d:\d\d:\d\d\.\d{3}Z)\] /;
const timestamp =
  /^\[?((?:\d{4}-\d{2}-\d{2}[ T])?\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d\d:?\d\d)?)\]?(?=\s|$)/;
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
    const stamp = timestamp ?? time ?? rest["@timestamp"] ?? rest.ts;
    const label = typeof level === "string" ? level.toUpperCase() : "";
    if (level !== undefined && !label) rest.level = level;
    let formatted = typeof stamp === "string" ? stamp : "";
    if (typeof stamp === "number") {
      const date = new Date(stamp < 1e12 ? stamp * 1000 : stamp);
      if (Number.isFinite(date.getTime())) formatted = date.toISOString();
    }
    if (formatted && timestamp == null && time == null) {
      if (rest["@timestamp"] != null) delete rest["@timestamp"];
      else delete rest.ts;
    }
    if (stamp !== undefined && !formatted) rest.timestamp = stamp;
    return {
      time: formatted,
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
  const lines = clean.split("\n").map((entry, index) => {
    const captured = entry.match(capture);
    const raw = entry.slice(captured?.[0].length ?? 0);
    const prefix = raw.match(/^([\w.:-]+)\s+\| ?/);
    const row = { raw, number: index + 1, source: prefix?.[1] ?? "" };
    const line = raw.slice(prefix?.[0].length ?? 0);
    const stamp = line.match(timestamp);
    const time = stamp?.[1] || captured?.[1] || "";
    let body = stamp ? line.slice(stamp[0].length).trimStart() : line;
    const inner = prefix && stamp && body.match(timestamp);
    if (inner) body = body.slice(inner[0].length).trimStart();
    const json = structured(body.trimStart());
    if (json) return { ...row, ...json, time: json.time || time };
    const match = body.trimStart().match(severity);
    return {
      ...row,
      time: inner?.[1] || time,
      level: match?.[1].toUpperCase() ?? "",
      message: match ? body.trimStart().slice(match[0].length) : body,
    };
  });
  // Some terminal reporters print a level and the text on separate lines.
  const rows = [];
  let pending;
  for (const line of lines) {
    if (!line.message.trim() && !line.details && !line.level) continue;
    if (pending && pending.source === line.source && !line.level) {
      rows.push({
        ...line,
        level: pending.level,
        time: pending.time || line.time,
        raw: pending.raw + "\n" + line.raw,
      });
      pending = undefined;
      continue;
    }
    if (
      pending &&
      (pending.source !== line.source ||
        pending.level !== line.level ||
        line.message.trim() ||
        line.details)
    )
      rows.push({ ...pending, message: pending.raw, level: "" });
    pending = undefined;
    if (line.level && !line.message.trim() && !line.details) pending = line;
    else rows.push(line);
  }
  if (pending) rows.push({ ...pending, message: pending.raw, level: "" });
  return rows;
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
