import React from "react";

import { SearchPicker } from "#ui/SearchPicker";

import { t } from "#i18n";

import { GrantKey } from "#model/accessTypes";

export function AccessScope({ choices, value, onChange, rule = false }) {
  const fallback = rule
    ? { id: "*", name: t("common.all") + " (*)" }
    : { id: "", name: t("portal.notSpecified") };
  const labels = {
    [GrantKey.Workspace]: t("common.workspace"),
    [GrantKey.Profile]: t("common.profile"),
    [GrantKey.Resource]: t("portal.resource"),
  };
  return (
    <div className="pt-fields">
      {Object.entries(labels).map(([field, label]) => (
        <div className="pt-field" key={field}>
          <span>{label}</span>
          <SearchPicker
            label={label}
            searchLabel={t("portal.searchByNameOrId")}
            placeholder={label}
            allowCustom
            items={[fallback, ...choices[field]]}
            value={value[field] ?? fallback.id}
            onSelect={(id) => onChange(field, id)}
          />
        </div>
      ))}
    </div>
  );
}
