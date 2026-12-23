import React, { useState } from "react";
import { createPortal } from "react-dom";
import { ChevronDown } from "lucide-react";

import { BindingPin } from "#features/resources/BindingPin";
import { Bindings } from "#features/resources/Bindings";
import { ProfileSelector } from "#features/resources/ProfileSelector";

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
          <BindingPin row={row} field="scope" scopeName={scopeName} />
          <ChevronDown />
        </span>
        {compact && (
          <small>
            {t(methods[row.control]) || row.control}
            {(row.ssh || row.connection) && " - SSH"}
            <BindingPin row={row} field="control" />
          </small>
        )}
      </button>
      {open &&
        createPortal(
          <Drawer title={row.title || row.name} close={() => setOpen(false)}>
            <label className="bindingProfile">
              {t("Workspace profile")}
              <ProfileSelector workspace={workspace} />
            </label>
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
