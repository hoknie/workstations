import React from "react";

import { CommandText } from "#features/resources/CommandText";

import { CopyValue } from "#ui/CopyValue";
import { Drawer } from "#ui/Drawer";
import { Spinner } from "#ui/Spinner";

import { useRuntime } from "#hooks/useRuntime";

import { serverMessage, t } from "#i18n";

import { Op } from "#model/operations";

import "./CommandDialog.css";

export function CommandDialog({ workspace, row, action, close }) {
  const { result, reload } = useRuntime(workspace, row.name);
  const shell = action === Op.Exec;
  const title = shell
    ? t("resources.containerShell")
    : t("resources.logCommand");
  const info = result?.info;
  const containers = (info?.containers ?? []).filter((c) =>
    shell ? c.shell : c.logs,
  );
  const logs = !shell && info?.logs;
  function command(value, label) {
    return (
      <CopyValue framed value={value} label={label}>
        <CommandText value={value} />
      </CopyValue>
    );
  }
  return (
    <Drawer
      centered
      title={title + " - " + (row.title || row.name)}
      close={close}
    >
      {!result ? (
        <div className="commandLoading" role="status">
          <Spinner />
          {t("common.loading")}
        </div>
      ) : result.error ? (
        <div role="alert">
          {serverMessage(result.error) || t("state.unavailable")}
          <button onClick={reload}>{t("common.retry")}</button>
        </div>
      ) : (
        <>
          {logs && command(logs)}
          {containers.map((c) => (
            <section key={c.id}>
              <h3>{c.name || c.id}</h3>
              {command(
                shell ? c.shell : c.logs,
                t("common.copy") + " - " + (c.name || c.id),
              )}
            </section>
          ))}
          {!logs && !containers.length && (
            <p role="status">
              {shell ? t("resources.noShell") : t("state.unavailable")}
            </p>
          )}
        </>
      )}
    </Drawer>
  );
}
