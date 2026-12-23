import React from "react";
import { Clock } from "lucide-react";

import { Select } from "#ui/Select";

import { t } from "#i18n";

export function Lifetime({ value, change, locked, rotate }) {
  return (
    <label className="tokenLifetime">
      {rotate ? t("Lifetime on rotation") : t("Token lifetime")}
      <Select
        icon={Clock}
        value={value}
        disabled={locked}
        onChange={(e) => change(e.target.value)}
      >
        <option value="">{t("No expiration")}</option>
        {[1, 7, 30, 90, 365].map((days) => (
          <option key={days} value={String(days * 86400)}>
            {days === 1 ? t("1 day") : t("{days} days", { days })}
          </option>
        ))}
      </Select>
    </label>
  );
}
