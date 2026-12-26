import React from "react";
import { Clock } from "lucide-react";

import { Select } from "#ui/Select";

import { t } from "#i18n";

export function Lifetime({ value, change, locked, rotate }) {
  return (
    <label className="uiField tokenLifetime">
      {rotate ? t("sharing.lifetimeOnRotation") : t("sharing.tokenLifetime")}
      <Select
        icon={Clock}
        value={value}
        disabled={locked}
        onChange={(e) => change(e.target.value)}
      >
        <option value="">{t("sharing.noExpiration")}</option>
        {[1, 7, 30, 90, 365].map((days) => (
          <option key={days} value={String(days * 86400)}>
            {days === 1 ? t("sharing.oneDay") : t("sharing.daysDays", { days })}
          </option>
        ))}
      </Select>
    </label>
  );
}
