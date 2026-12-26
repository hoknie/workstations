import { locale, t } from "#i18n";
import { states } from "#i18n/states";

export const labels = {
  up: "common.start",
  stop: "common.stop",
  restart: "common.restart",
  switch: "common.switchProfile",
  down: "common.stopAll",
  logs: "common.logs",
  status: "common.refresh",
};
export const active = (s) => s.state === "running";
const failed = (s) =>
  s.health === "unhealthy" ||
  ["dead", "restarting", "unknown", "remote"].includes(s.state);
export const tone = (s) =>
  failed(s)
    ? "red"
    : s.health === "starting"
      ? "orange"
      : active(s)
        ? "green"
        : "gray";
export const status = (s) => (active(s) && s.health) || s.state;

export const filters = {
  All: () => true,
  Running: active,
  Stopped: (s) => ["stopped", "absent", "exited", "created"].includes(s.state),
  Problems: failed,
};
export const running = (s) => active(s) || s.state === "restarting";
export const describe = (key) =>
  Object.hasOwn(states, key) ? t(states[key]) : key;

export function formatCpu(percent, language = locale) {
  if (!Number.isFinite(percent) || percent < 0) return null;
  return (percent / 100).toLocaleString(language, {
    style: "percent",
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  });
}

// ps reports resident memory in KiB.
export function formatMemory(rss, language = locale) {
  if (rss == null || String(rss).trim() === "") return null;
  let value = Number(rss);
  if (!Number.isFinite(value) || value < 0) return null;
  const units = language === "ru" ? ["КБ", "МБ", "ГБ"] : ["KB", "MB", "GB"];
  let index = 0;
  while (index < units.length - 1 && value >= 1024) {
    value /= 1024;
    index++;
  }
  return (
    value.toLocaleString(language, { maximumFractionDigits: 1 }) +
    " " +
    units[index]
  );
}
