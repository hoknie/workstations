import { t } from "#i18n";
import { states } from "#i18n/states";

export const labels = {
  up: "Start",
  stop: "Stop",
  restart: "Restart",
  switch: "Switch profile",
  down: "Stop all",
  logs: "Logs",
  status: "Refresh",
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
