import React, { useEffect, useMemo, useState } from "react";
import { isMap, parseDocument } from "yaml";

import { PortalError } from "#portal/PortalError";

import { Select } from "#ui/Select";
import { YamlEditor } from "#ui/YamlEditor";

import { t } from "#i18n";

import { date } from "#model/portal";
import { portalConfigIssue } from "#model/portalConfig";

const workspaceFields = ["name", "default_profile", "ui.port"];
const portalFields = [
  "organization",
  "intervals.active",
  "intervals.background",
  "intervals.offline",
  "intervals.heartbeat",
  "intervals.reconnect",
];
export function PortalConfig({ ctx, workspace }) {
  const path =
    (workspace ? "/workspaces/" + encodeURIComponent(workspace) : "") +
    "/config";
  const [value, set] = useState("");
  const [current, update] = useState(null);
  const [versions, history] = useState([]);
  const [error, fail] = useState("");
  const [checked, review] = useState(false);
  const [busy, wait] = useState(false);
  const [restore, restoreFrom] = useState("");
  const [compare, against] = useState("");
  const { api } = ctx;
  function load(signal) {
    api(path, undefined, { signal })
      .then((doc) => {
        update(doc);
        set(doc.yaml);
      })
      .catch((e) => fail(e));
    api(path + "/history", undefined, { signal })
      .then(history)
      .catch(() => {});
  }
  useEffect(() => {
    const c = new AbortController();
    load(c.signal);
    return () => c.abort();
  }, [path]);
  const keys = workspace ? workspaceFields : portalFields;
  const doc = useMemo(() => parseDocument(value), [value]);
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
  function edit(next, revision = "") {
    restoreFrom(revision);
    review(false);
    set(next);
    fail("");
  }
  async function submit(check) {
    wait(true);
    review(false);
    try {
      await api(path, {
        ...(restore ? { restore } : { yaml: value }),
        revision: current.revision,
        check,
      });
      fail("");
      if (check) review(true);
      else {
        ctx.status(t("common.saved"));
        edit(value);
        against("");
        load();
        ctx.refresh();
      }
    } catch (e) {
      fail(
        check && !workspace && e.status === 400
          ? new Error(portalConfigIssue(doc, portalFields))
          : e,
      );
    } finally {
      wait(false);
    }
  }
  const base =
    versions.find((v) => String(v.revision) === compare)?.yaml ??
    current?.yaml ??
    "";
  const before = base.split("\n"),
    after = value.split("\n");
  const diff =
    compare &&
    Array.from({ length: Math.max(before.length, after.length) }, (_, i) =>
      before[i] === after[i]
        ? []
        : [
            before[i] != null ? "- " + before[i] : null,
            after[i] != null ? "+ " + after[i] : null,
          ],
    )
      .flat()
      .filter(Boolean)
      .join("\n");
  return (
    <section className="pt-stack">
      {error && (
        <PortalError error={error} reauthenticate={ctx.reauthenticate} />
      )}
      {current && (
        <fieldset disabled={busy} className="pt-stack">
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
                {t("portal.discardChanges")}
              </button>
            )}
          </div>
          {!restore && !doc.errors.length && isMap(doc.contents) && (
            <div className="pt-fields">
              {keys.map((name) => {
                const segments = name.split(".");
                const old = doc.getIn(segments);
                return (
                  <label key={name} className="pt-field">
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
                          ? String(ctx.me.intervals?.[segments[1]] ?? "")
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
                              [
                                "organization",
                                "name",
                                "default_profile",
                              ].includes(name)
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
}
