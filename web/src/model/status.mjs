import { locale, t } from "#i18n";
import { states } from "#i18n/states";

import { Language, Tone } from "#model/appearance";
import { Op } from "#model/operations";
import { Health, ResourceFilter, ResourceState } from "#model/resources";

export const labels = {
  [Op.Up]: "common.start",
  [Op.Stop]: "common.stop",
  [Op.Restart]: "common.restart",
  [Op.Switch]: "common.switchProfile",
  [Op.Down]: "common.stopAll",
  [Op.Logs]: "common.logs",
  [Op.Status]: "common.refresh",
};
export const active = (s) => s.state === ResourceState.Running;
const failed = (s) =>
  s.health === Health.Unhealthy ||
  [
    ResourceState.Dead,
    ResourceState.Restarting,
    ResourceState.Unknown,
    ResourceState.Remote,
  ].includes(s.state);
export const tone = (s) =>
  failed(s)
    ? Tone.Red
    : s.health === Health.Starting
      ? Tone.Orange
      : active(s)
        ? Tone.Green
        : Tone.Gray;
export const status = (s) => (active(s) && s.health) || s.state;

export const filters = {
  [ResourceFilter.All]: () => true,
  [ResourceFilter.Running]: active,
  [ResourceFilter.Stopped]: (s) =>
    [
      ResourceState.Stopped,
      ResourceState.Absent,
      ResourceState.Exited,
      ResourceState.Created,
    ].includes(s.state),
  [ResourceFilter.Problems]: failed,
};
export const running = (s) => active(s) || s.state === ResourceState.Restarting;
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
  const units =
    language === Language.Russian ? ["КБ", "МБ", "ГБ"] : ["KB", "MB", "GB"];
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
