import React from "react";
import { useState } from "react";
import { createPortal } from "react-dom";

import { Drawer } from "#ui/Drawer";

import { t } from "#i18n";

import "./ConfirmationDialog.css";

export function ConfirmationDialog({
  title,
  label = t("common.confirm"),
  requiredName,
  close,
  confirm,
  busy,
  children,
}) {
  const [value, change] = useState("");
  return createPortal(
    <Drawer centered title={title} close={close}>
      {children}
      {requiredName != null && (
        <label className="uiField confirmationField">
          {t("portal.typeNameToConfirm", { name: requiredName })}
          <input
            autoComplete="off"
            value={value}
            onChange={(e) => change(e.target.value)}
          />
        </label>
      )}
      <div className="controls confirmation">
        <button type="button" onClick={close}>
          {t("common.cancel")}
        </button>
        <button
          type="button"
          className="primary"
          disabled={busy || (requiredName != null && value !== requiredName)}
          onClick={() => confirm(value)}
        >
          {label}
        </button>
      </div>
    </Drawer>,
    document.body,
  );
}
