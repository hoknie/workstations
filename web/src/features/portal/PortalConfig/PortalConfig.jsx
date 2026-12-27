import React from "react";
import { isMap } from "yaml";

import { ConfigurationFields } from "#features/portal/ConfigurationFields";
import { PortalError } from "#features/portal/PortalError";

import { Confirmation } from "#ui/Confirmation";
import { Drawer } from "#ui/Drawer";
import { Select } from "#ui/Select";
import { YamlEditor } from "#ui/YamlEditor";

import { useDraftGuard } from "#hooks/useDraftGuard";
import { usePortalConfig } from "#hooks/usePortalConfig";

import { t } from "#i18n";

import { date } from "#model/portal";

export function PortalConfig({ ctx, workspace, close, title }) {
  const {
    submitting,
    error,
    current,
    versions,
    checked,
    busy,
    restore,
    compare,
    against,
    keys,
    doc,
    value,
    edit,
    submit,
    base,
    fail,
    retry,
    reload,
    dirty,
    diff,
  } = usePortalConfig(ctx, workspace);
  const { confirmation, dismiss } = useDraftGuard({
    dirty,
    busy: submitting,
    route: ctx.route,
    close,
  });
  const editor = (
    <section className="uiStack">
      <Confirmation request={confirmation} />
      {retry && <button onClick={reload}>{t("common.retry")}</button>}
      {error && (
        <PortalError error={error} reauthenticate={ctx.reauthenticate} />
      )}
      {current && (
        <fieldset disabled={busy} className="uiStack">
          <div className="controls">
            <small title={String(current.revision)}>
              {t("portal.revision")} · {String(current.revision).slice(0, 9)}
            </small>
            {versions.length > 0 && (
              <Select
                aria-label={t("portal.compareWith")}
                value={compare}
                onChange={(e) => against(e.target.value)}
              >
                <option value="">{t("common.current")}</option>
                {versions.map((v) => (
                  <option key={v.revision} value={v.revision}>
                    {date(v.created)} · {String(v.revision).slice(0, 8)}
                  </option>
                ))}
              </Select>
            )}
            {compare && (
              <button
                onClick={() => {
                  edit(base, compare);
                  against("");
                }}
              >
                {t("portal.restoreRevision")}
              </button>
            )}
            {(restore || value !== current.yaml) && (
              <button
                onClick={() => {
                  edit(current.yaml);
                  against("");
                }}
              >
                {t("common.discardChanges")}
              </button>
            )}
          </div>
          {!restore && !doc.errors.length && isMap(doc.contents) && (
            <ConfigurationFields
              doc={doc}
              keys={keys}
              intervals={ctx.me.intervals}
              edit={edit}
              fail={fail}
            />
          )}
          <YamlEditor
            doc={doc}
            aria-label={t("portal.configuration")}
            value={value}
            readOnly={!!restore}
            onChange={(e) => edit(e.target.value)}
          />
          {doc.errors.length > 0 && <p role="alert">{doc.errors[0].message}</p>}
          {compare && diff && <pre>{diff}</pre>}
          {checked && (
            <p role="status">
              {workspace
                ? t("portal.workspaceWarning")
                : t("portal.configurationIsValid")}
            </p>
          )}
          <div className="controls">
            <button
              disabled={busy || !!doc.errors.length}
              onClick={() => submit(true)}
            >
              {t("portal.validate")}
            </button>
            <button
              disabled={
                busy || !checked || (!restore && value === current.yaml)
              }
              className="primary"
              onClick={() => submit(false)}
            >
              {t("common.save")}
            </button>
          </div>
        </fieldset>
      )}
    </section>
  );
  return workspace ? (
    <Drawer wide title={title} close={dismiss}>
      {editor}
    </Drawer>
  ) : (
    editor
  );
}
