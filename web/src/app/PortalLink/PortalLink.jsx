import React, { useState } from "react";
import { PanelsTopLeft } from "lucide-react";

import { Drawer } from "#ui/Drawer";

import { t } from "#i18n";

import { Op, PortalTask } from "#model/operations";

const command = "ws portal process start";
export function PortalLink({ socket, online }) {
  const [info, set] = useState(null);
  async function open(register = false) {
    set({ pending: true });
    try {
      const result = await socket.current.request({
        action: Op.Portal,
        names: [],
        ...(register ? { task: PortalTask.Register } : {}),
      });
      const url = new URL(result.url);
      if (
        !result.available ||
        url.protocol !== "http:" ||
        url.hostname !== "127.0.0.1"
      )
        throw Error();
      set({ ...result, registered: register || result.registered });
    } catch {
      set({ available: false });
    }
  }
  return (
    <>
      <button
        className="icon"
        aria-label={t("portal.openPortal")}
        title={t("portal.openPortal")}
        disabled={!online}
        onClick={() => open()}
      >
        <PanelsTopLeft />
      </button>
      {info && (
        <Drawer
          centered
          title={t("portal.workstationPortal")}
          close={() => set(null)}
        >
          {info.pending ? (
            <p>{t("common.loading")}</p>
          ) : info.available ? (
            <>
              <a href={info.url}>{t("portal.openPortal")}</a>
              {info.registered ? (
                <p>{t("portal.workspaceRegistered")}</p>
              ) : (
                <button onClick={() => open(true)}>
                  {t("portal.addToPortal")}
                </button>
              )}
            </>
          ) : (
            <>
              <p>{t("portal.startHint")}</p>
              <pre>
                <code>{command}</code>
              </pre>
            </>
          )}
        </Drawer>
      )}
    </>
  );
}
