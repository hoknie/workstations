import React from "react";

import { SearchPicker } from "#ui/SearchPicker";

import { t } from "#i18n";

export function AccessScope({ choices, value, onChange, rule = false }) {
  const fallback = rule
    ? { id: "*", name: t("common.all") + " (*)" }
    : { id: "", name: t("portal.notSpecified") };
  const labels = {
    workspace: t("common.workspace"),
    profile: t("common.profile"),
    resource: t("portal.resource"),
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
