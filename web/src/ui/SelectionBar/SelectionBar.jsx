import React from "react";
import { X } from "lucide-react";

import { t } from "#i18n";

import "./SelectionBar.css";

export function SelectionBar({ count, clear, children }) {
  if (!count) return null;
  return (
    <div
      className="batch uiPanel"
      role="group"
      aria-label={t("common.selected")}
    >
      <strong aria-live="polite">
        {t("common.selected")} · {count}
      </strong>
      <div className="batchActions">{children}</div>
      <button
        type="button"
        className="icon"
        aria-label={t("resources.clearSelection")}
        title={t("portal.clear")}
        onClick={clear}
      >
        <X />
      </button>
    </div>
  );
}
