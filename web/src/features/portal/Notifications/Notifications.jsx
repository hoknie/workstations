import React from "react";
import { CheckCheck } from "lucide-react";

import { FeedError } from "#features/portal/FeedError";

import { Drawer } from "#ui/Drawer";
import { EmptyState } from "#ui/EmptyState";

import { useDrawerRequest } from "#hooks/useDrawerRequest";

import { t } from "#i18n";

import { date, notificationText, pathFor } from "#model/portal";

export function Notifications({ ctx, close }) {
  const { notifications, errors, refresh, api, route, entries } = ctx;
  const { message, busy, send } = useDrawerRequest({ refresh, close });
  return (
    <Drawer title={t("portal.notifications")} close={close}>
      {errors.notifications && (
        <FeedError error={errors.notifications} retry={refresh} />
      )}
      {!errors.notifications && notifications.length === 0 && (
        <EmptyState>{t("portal.noNotifications")}</EmptyState>
      )}
      {notifications.length > 0 && (
        <button
          className="pt-read-all"
          disabled={busy || !notifications.some((n) => !n.read)}
          onClick={() => send(() => api("/notifications/read-all", {}), null)}
        >
          <CheckCheck />
          {t("portal.markAllAsRead")}
        </button>
      )}
      {message && <p role="alert">{message}</p>}
      {notifications.map((n) => {
        const text = notificationText(n, entries);
        return (
          <button
            key={n.id}
            disabled={busy}
            className="pt-notice"
            onClick={() =>
              send(
                () => api("/notifications/" + encodeURIComponent(n.id), {}),
                () => {
                  close();
                  if (n.workspace) route.go(pathFor(n.workspace));
                },
              )
            }
          >
            <b>
              {!n.read && <i />}
              {text.title}
            </b>
            {text.message}
            <small>{date(n.created)}</small>
          </button>
        );
      })}
    </Drawer>
  );
}
