import React from "react";
import { Pin } from "lucide-react";

import { t } from "#i18n";

import { methods } from "#model/workspace";

import "./BindingPin.css";

export function BindingPin({ row, field, scopeName }) {
  if (!row.binding?.[field] || (field === "control" && row.control === "api"))
    return null;
  const label =
    (field === "scope" ? t("common.environment") : t("common.control")) +
    " - " +
    t("common.manualBinding");
  const value =
    field === "scope"
      ? scopeName(row.profile_scope)
      : row.profile_control && t(methods[row.profile_control]);
  const description = value
    ? t("resources.fromProfileValue", { value })
    : undefined;
  return (
    <span
      className="bindingPin"
      role="img"
      aria-label={label}
      aria-description={description}
      title={description ? label + "\n" + description : label}
    >
      <Pin fill="currentColor" aria-hidden="true" />
    </span>
  );
}
