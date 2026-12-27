import React from "react";

import { t } from "#i18n";

export function ConfigurationFields({ doc, keys, intervals, edit, fail }) {
  const labels = {
    organization: t("portal.organization"),
    name: t("common.name"),
    default_profile: t("portal.defaultProfile"),
    "ui.port": t("portal.uiPort"),
    "intervals.active": t("portal.activeRefreshS"),
    "intervals.background": t("portal.backgroundRefreshS"),
    "intervals.offline": t("portal.offlineRefreshS"),
    "intervals.heartbeat": t("portal.heartbeatS"),
    "intervals.reconnect": t("portal.reconnectDelayS"),
  };
  return (
    <div className="uiFields">
      {keys.map((name) => {
        const segments = name.split(".");
        const old = doc.getIn(segments);
        return (
          <label key={name} className="uiField">
            {labels[name]}
            <input
              type={
                name === "ui.port" || segments[0] === "intervals"
                  ? "number"
                  : "text"
              }
              min="1"
              placeholder={
                segments[0] === "intervals"
                  ? String(intervals?.[segments[1]] ?? "")
                  : undefined
              }
              defaultValue={old ?? ""}
              key={String(old)}
              onBlur={(e) => {
                if (e.target.value === String(old ?? "")) return;
                try {
                  if (!e.target.value) doc.deleteIn(segments);
                  else
                    doc.setIn(
                      segments,
                      ["organization", "name", "default_profile"].includes(name)
                        ? e.target.value
                        : Number(e.target.value),
                    );
                  edit(doc.toString());
                } catch {
                  fail(new Error(t("portal.requestFailed")));
                }
              }}
            />
          </label>
        );
      })}
    </div>
  );
}
