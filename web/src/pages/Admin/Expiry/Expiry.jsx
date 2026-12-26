import React from "react";

import { t } from "#i18n";

export function Expiry({ entry }) {
  if (!entry.expires_at) return t("sharing.noExpiration");
  const date = new Date(entry.expires_at * 1000);
  return (
    <time dateTime={date.toISOString()}>
      {entry.expired ? t("sharing.expired") : t("common.expires")}{" "}
      {date.toLocaleString(document.documentElement.lang)}
    </time>
  );
}
