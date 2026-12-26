import React from "react";
import { X } from "lucide-react";

import { SearchPicker } from "#ui/SearchPicker";

import { t } from "#i18n";

import "./MultiPicker.css";

export function MultiPicker({
  label,
  items = [],
  values = [],
  onChange,
  allowCustom = false,
  customLabel,
}) {
  const available = items.filter((item) => !values.includes(item.id));
  return (
    <div className="multiPicker">
      <span>{label}</span>
      {values.length > 0 && (
        <div className="controls">
          {values.map((id) => {
            const title = items.find((item) => item.id === id)?.name || id;
            return (
              <button
                type="button"
                key={id}
                title={id}
                aria-label={t("common.removeName", { name: title })}
                onClick={() => onChange(values.filter((value) => value !== id))}
              >
                {title}
                <X />
              </button>
            );
          })}
        </div>
      )}
      <SearchPicker
        items={available}
        label={label}
        searchLabel={t("common.search")}
        placeholder={
          available.length || allowCustom
            ? t("common.add")
            : t("common.noEntries")
        }
        disabled={!allowCustom && !available.length}
        allowCustom={allowCustom}
        customLabel={customLabel}
        onSelect={(id) => {
          if (!values.includes(id)) onChange([...values, id]);
        }}
      />
    </div>
  );
}
