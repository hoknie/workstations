import { useEffect, useMemo, useRef } from "react";

import { usePortalPolling } from "#hooks/usePortalPolling";
import { usePortalPreferences } from "#hooks/usePortalPreferences";

import { describeWorkspace } from "#model/portal";
import { PortalPage } from "#model/portalTypes";

import { emptyPage } from "#api/notificationPage";

const empty = {
  errors: {},
  entries: [],
  operations: [],
  organizations: [],
  notifications: [],
};

export function usePortal(api, me, token, route, showProgress) {
  const cacheCurrent = useRef(() => {});
  const bump = useRef(() => {});
  const cfg = me.intervals || {};
  const active = route.page === PortalPage.Workspace ? route.id : null;

  const { prefs, prefsRef, preferences, unsaved, initialize, shellError } =
    usePortalPreferences(api, bump, cacheCurrent);
  const { state, snapshots, error, offline, busy, reload } = usePortalPolling({
    me,
    api,
    token,
    active,
    showProgress,
    prefsRef,
    initialize,
    bump,
    cacheCurrent,
  });
  const refresh = () => {
    if (latest.current) reload.current(latest.current);
    bump.current();
  };
  const { entries, operations, organizations, notifications } = state || empty;
  const list = useMemo(
    () => entries.map((e) => describeWorkspace(e, snapshots[e.id], operations)),
    [entries, snapshots, operations],
  );
  const current = list.find((e) => e.id === active);
  const latest = useRef(current);
  latest.current = current;
  useEffect(() => {
    if (!current) return;
    const read = () => latest.current && reload.current(latest.current);
    read();
    const timer = setInterval(read, (cfg.active || 2) * 1000);
    return () => clearInterval(timer);
  }, [current?.id, !!current?.data, cfg.active]);
  return {
    api,
    me,
    route,
    ready: !!state,
    offline: offline && prefs.offline,
    entries: list,
    current,
    operations,
    organizations,
    notifications,
    notificationPage: state?.notificationPage ?? emptyPage,
    refresh,
    prefs,
    preferences,
    busy,
    unsaved,
    errors: (state || empty).errors,
    error: error || shellError,
  };
}
