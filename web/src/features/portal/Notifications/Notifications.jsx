import React, { useEffect, useState } from "react";
import { CheckCheck, Trash2 } from "lucide-react";

import { FeedError } from "#features/portal/FeedError";
import { NotificationLogs } from "#features/portal/NotificationLogs";
import { OperationNotice } from "#features/portal/OperationNotice";

import { Confirmation } from "#ui/Confirmation";
import { Drawer } from "#ui/Drawer";
import { EmptyState } from "#ui/EmptyState";

import { useConfirmation } from "#hooks/useConfirmation";
import { useDrawerRequest } from "#hooks/useDrawerRequest";
import { useNotificationPages } from "#hooks/useNotificationPages";

import { serverMessage, t } from "#i18n";

import { formatTitle } from "#model/operation";
import { logService } from "#model/operationNotices";
import { date, notificationText, pathFor } from "#model/portal";
import { NotificationFilter, PortalPage } from "#model/portalTypes";

import "./Notifications.css";

export function Notifications({ ctx, close }) {
  const { notificationPage, errors, refresh, api, route, entries } = ctx;
  const { message, busy, send } = useDrawerRequest({ refresh, close });
  const { active, byNotice } = ctx.notices;
  const page = useNotificationPages(api, notificationPage, refresh);
  const confirmation = useConfirmation(notificationPage.revision, busy);
  const failures = ctx.failures.filter(
    (item) => page.filter !== NotificationFilter.Unread || !item.read,
  );
  const unread =
    Object.keys(notificationPage.unread).length > 0 ||
    ctx.failures.some((item) => !item.read);
  const filters = [
    [NotificationFilter.All, t("common.all")],
    [NotificationFilter.Unread, t("portal.unread")],
    [NotificationFilter.Errors, t("portal.notificationErrors")],
  ];
  async function clear() {
    if (
      await confirmation.ask({
        title: t("portal.clearNotifications"),
        label: t("common.clear"),
      })
    )
      send(
        () => api("/notifications", undefined, { method: "DELETE" }),
        ctx.clearFailures,
      );
  }
  const [selected, select] = useState(null);
  const entry = selected && entries.find((e) => e.id === selected.workspace);
  const service =
    selected && logService(entry, selected.profile, selected.name);
  useEffect(() => {
    if (selected && !service) select(null);
  }, [selected, service]);
  const logs = ({ workspace, profile }, name) =>
    select({ workspace, profile, name });
  const operation = (job, notice) => (
    <OperationNotice
      key={job.id}
      job={job}
      logs={logs}
      notice={notice}
      markOnCollapse={page.filter === NotificationFilter.Unread}
      entry={entries.find((e) => e.id === job.workspace)}
      disabled={busy || !!errors.operations}
      cancel={() =>
        send(
          () =>
            api("/operations/" + encodeURIComponent(job.id) + "/cancel", {}),
          null,
        )
      }
      mark={() =>
        send(
          () => api("/notifications/" + encodeURIComponent(notice.id), {}),
          null,
        )
      }
      history={() => {
        close();
        route.go(pathFor(job.workspace, PortalPage.Activity));
      }}
    />
  );
  return (
    <>
      <Drawer title={t("portal.notifications")} close={close}>
        {errors.notifications && (
          <FeedError error={errors.notifications} retry={refresh} />
        )}
        {errors.operations && (
          <FeedError error={errors.operations} retry={refresh} />
        )}
        {active.map((job) => operation(job))}
        <div className="uiNav noticeFilters">
          {filters.map(([value, label]) => (
            <button
              key={value}
              aria-pressed={page.filter === value}
              onClick={() => page.select(value)}
            >
              {label}
            </button>
          ))}
        </div>
        {(notificationPage.total > 0 || ctx.failures.length > 0) && (
          <div className="controls noticeActions">
            <button
              disabled={busy || !unread}
              onClick={() =>
                send(() => api("/notifications/read-all", {}), ctx.readFailures)
              }
            >
              <CheckCheck /> {t("portal.markAllAsRead")}
            </button>
            <button disabled={busy || !!errors.notifications} onClick={clear}>
              <Trash2 /> {t("portal.clearNotifications")}
            </button>
          </div>
        )}
        {failures.slice(0, page.limit).map((item) => (
          <section key={item.id} className="uiCard">
            <b>{formatTitle(item.title)}</b>
            <p role="alert">{serverMessage(item.error)}</p>
            {item.targets.map(
              (target) =>
                logService(
                  entries.find((e) => e.id === item.workspace),
                  item.profile,
                  target.id,
                ) && (
                  <button key={target.id} onClick={() => logs(item, target.id)}>
                    {t("common.logs")} {target.name}
                  </button>
                ),
            )}
            <button onClick={() => ctx.dismissFailure(item.id)}>
              {t("common.close")}
            </button>
          </section>
        ))}
        {!errors.notifications &&
          !page.loading &&
          !page.error &&
          !active.length &&
          !failures.length &&
          !page.items.length && (
            <EmptyState>
              {!notificationPage.total || page.filter === NotificationFilter.All
                ? t("portal.noNotifications")
                : t("portal.noMatchingNotifications")}
            </EmptyState>
          )}
        {message && <p role="alert">{message}</p>}
        {page.items
          .slice(0, Math.max(0, page.limit - failures.length))
          .map((n) => {
            const job = byNotice.get(n.id);
            if (job) return operation(job, n);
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
        {page.error && <FeedError error={page.error} retry={page.more} />}
        {page.loading && <span role="status">{t("common.loading")}</span>}
        {(page.hasMore || failures.length + page.items.length > page.limit) &&
          !page.loading &&
          !page.error && (
            <button onClick={page.more}>{t("portal.showMore")}</button>
          )}
      </Drawer>
      <Confirmation request={confirmation}>
        <p>{t("portal.clearNotificationsHint")}</p>
      </Confirmation>
      {service && (
        <NotificationLogs
          ctx={ctx}
          entry={entry}
          service={service}
          close={() => select(null)}
          exit={close}
        />
      )}
    </>
  );
}
