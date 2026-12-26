import React from "react";
import { Globe } from "lucide-react";

import { SearchPicker } from "#ui/SearchPicker";

import { t } from "#i18n";

import { ScopeType } from "#model/resources";

export function EnvironmentPicker({
  data,
  value,
  onSelect,
  disabled,
  bindingRow,
  profileLabel,
}) {
  const counts = new Map();
  if (!bindingRow) {
    for (const { scope } of data.services)
      counts.set(scope, (counts.get(scope) || 0) + 1);
  }
  const items = [
    {
      id: "",
      name: bindingRow ? profileLabel : t("resources.allEnvironments"),
    },
    ...(data.scopes ?? []).map((item) => ({ ...item, detail: meta(item) })),
  ];
  function meta(item) {
    if (!bindingRow) return "(" + (counts.get(item.id) || 0) + ")";
    return [
      (item.read_only || item.type !== ScopeType.Local) && t("common.readOnly"),
      item.id === bindingRow.scope && t("common.current"),
    ]
      .filter(Boolean)
      .join(" - ");
  }
  return (
    <SearchPicker
      icon={Globe}
      label={t("common.environment")}
      searchLabel={t("resources.searchByEnvironmentNameOrId")}
      items={items}
      value={value}
      disabled={disabled}
      onSelect={onSelect}
      formatValue={({ name, id, detail }) =>
        [name || id, detail].filter(Boolean).join(bindingRow ? " - " : " ")
      }
      renderMeta={({ detail }) => detail && <small>{detail}</small>}
    />
  );
}
