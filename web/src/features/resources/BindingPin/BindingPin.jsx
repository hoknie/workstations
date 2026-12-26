import React from "react";
import { Pin } from "lucide-react";

import { t } from "#i18n";

import { BindingField, Control } from "#model/resources";
import { methods } from "#model/workspace";

import "./BindingPin.css";

export function BindingPin({ row, field, scopeName }) {
  if (
    !row.binding?.[field] ||
    (field === BindingField.Control && row.control === Control.Api)
  )
    return null;
  const label =
    (field === BindingField.Scope
      ? t("common.environment")
      : t("common.control")) +
    " - " +
    t("common.manualBinding");
  const value =
    field === BindingField.Scope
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
