import { t } from "#i18n";

import { notificationText } from "#model/portal";
import { NotificationFilter } from "#model/portalTypes";

import { emptyPage, notificationPage } from "./notificationPage.mjs";

export function portalFeeds() {
  let unread;
  let previous = {
    operations: [],
    organizations: [],
    notificationPage: emptyPage,
  };
  function publish(notifications, items, prefs) {
    const alerts = notifications.filter((n) => !n.read);
    if (
      unread &&
      prefs.browser &&
      window.Notification?.permission === "granted"
    ) {
      for (const item of alerts
        .filter((n) => !unread.has(n.id) && !prefs.muted?.includes(n.workspace))
        .slice(0, 3)) {
        try {
          const { title, message } = notificationText(item, items);
          new Notification(title || t("portal.workstationPortal"), {
            body: message || title || t("portal.newActivity"),
            tag: item.workspace || item.id,
          });
        } catch {
          /* Some devices require a service worker. */
        }
      }
    }
    unread = new Set(alerts.map((n) => n.id));
  }
  return async function load(read, team, signal, prefsRef) {
    const errors = {};
    async function feed(key) {
      try {
        const result = await read("/" + key);
        if (!Array.isArray(result)) throw new Error();
        return result;
      } catch (error) {
        errors[key] = error;
        return [401, 403, 404].includes(error.status) ? [] : previous[key];
      }
    }
    const [entries, operations, organizations, page] = await Promise.all([
      read("/workspaces"),
      feed("operations"),
      team ? [] : feed("organizations"),
      notificationPage(read, NotificationFilter.All).catch((error) => {
        errors.notifications = error;
        return [401, 403, 404].includes(error.status)
          ? emptyPage
          : previous.notificationPage;
      }),
    ]);
    if (signal.aborted) return;
    if (!errors.notifications) publish(page.items, entries, prefsRef.current);
    previous = { operations, organizations, notificationPage: page };
    return { entries, ...previous, notifications: page.items, errors };
  };
}
