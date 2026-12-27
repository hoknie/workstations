import React from "react";

import { Output } from "#features/logs/Output";

import { Drawer } from "#ui/Drawer";

import { usePortalLogs } from "#hooks/usePortalLogs";

import { t } from "#i18n";

import { pathFor, portalKey } from "#model/portal";
import { PortalPage } from "#model/portalTypes";

export function NotificationLogs({ ctx, entry, service, close, exit }) {
  const { me, api, route } = ctx;
  const { result, loadEarlier, refresh } = usePortalLogs({
    api,
    workspace: entry.id,
    name: service.name,
    profile: entry.data.profile,
    interval: (me.intervals?.active || 2) * 1000,
  });
  return (
    <Drawer
      wide
      fill
      title={
        t("common.logs") +
        " · " +
        entry.name +
        " · " +
        (service.title || service.name)
      }
      close={close}
    >
      <Output
        key={result.id}
        result={result}
        loadEarlier={loadEarlier}
        storageKey={portalKey(me, [entry.id, entry.organization_user])}
        run={refresh}
        inspect={() => {
          exit();
          route.go(pathFor(entry.id, PortalPage.Resources, service.name));
        }}
      />
    </Drawer>
  );
}
