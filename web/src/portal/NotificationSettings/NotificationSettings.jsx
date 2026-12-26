import React from "react";
import { Bell, BellOff } from "lucide-react";

import { EmptyState } from "#ui/EmptyState";
import { Toggle } from "#ui/Toggle";

import { t } from "#i18n";

export function NotificationSettings({ ctx, run, busy }) {
  const { entries, prefs, preferences } = ctx;
  return (
    <>
      <button
        disabled={busy || !window.Notification}
        onClick={() =>
          run(async () =>
            preferences({
              browser:
                !prefs.browser &&
                (await Notification.requestPermission()) === "granted",
            }),
          )
        }
      >
        {prefs.browser ? <BellOff /> : <Bell />}
        {prefs.browser
          ? t("portal.disableBrowserNotifications")
          : t("portal.enableBrowserNotifications")}
      </button>
      <h3>{t("common.workspaces")}</h3>
      <div>
        {!entries.length && (
          <EmptyState icon={Bell}>{t("common.noEntries")}</EmptyState>
        )}
        {entries.map((e) => (
          <Toggle
            key={e.id}
            checked={!prefs.muted?.includes(e.id)}
            onChange={(ev) =>
              preferences({
                muted: ev.target.checked
                  ? (prefs.muted || []).filter((id) => id !== e.id)
                  : [...(prefs.muted || []), e.id],
              })
            }
          >
            {e.name}
          </Toggle>
        ))}
      </div>
    </>
  );
}
