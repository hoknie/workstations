import React, { useState } from "react";
import { createPortal } from "react-dom";
import { ChevronDown, Pin } from "lucide-react";

import { Bindings } from "#features/resources/Bindings";

import { Drawer } from "#ui/Drawer";

import { t } from "#i18n";

import { methods } from "#model/workspace";

import "./EnvironmentSelector.css";

export function EnvironmentSelector({ row, workspace, compact }) {
  const { data, disabled, bind, scopeName } = workspace;
  const [open, setOpen] = useState(false);
  const current = scopeName(row.scope);
  if (!data.scopes?.length) return <span>{current}</span>;
  return (
    <>
      <button
        className={compact ? "target" : "environmentButton"}
        aria-haspopup="dialog"
        aria-expanded={open}
        title={t("Edit binding")}
        onClick={() => setOpen(true)}
      >
        <span>
          {compact ? current : <span title={current}>{current}</span>}
          {row.binding && <Pin />}
          <ChevronDown />
        </span>
        {compact && (
          <small>
            {t(methods[row.control]) || row.control}
            {row.connection && " - SSH"}
          </small>
        )}
      </button>
      {open &&
        createPortal(
          <Drawer title={row.title || row.name} close={() => setOpen(false)}>
            <h3>{t("Environment")}</h3>
            <div className="environmentChoices">
              {data.scopes.map((s) => (
                <div key={s.id} aria-current={row.scope === s.id}>
                  <strong>{s.name || s.id}</strong>
                  <small>
                    {s.type === "local" ? t("Local") : "API"}
                    {s.read_only || s.type !== "local"
                      ? " - " + t("Read only")
                      : ""}
                  </small>
                  {row.scope === s.id && <b>{t("Current")}</b>}
                </div>
              ))}
            </div>
            <Bindings
              key={data.profile}
              row={row}
              data={data}
              disabled={disabled}
              bind={bind}
            />
          </Drawer>,
          document.body,
        )}
    </>
  );
}
