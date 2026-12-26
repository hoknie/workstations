import React from "react";
import { ExternalLink } from "lucide-react";

import { CopyValue } from "#ui/CopyValue";

import { t } from "#i18n";

import { webUrl } from "#model/workspace";

export function Address({ name, value, compact = false }) {
  const href = webUrl(value);
  const label = compact ? value.replace(/^\w+:\/\//, "") : value;
  if (href)
    return (
      <a title={value} href={href} target="_blank" rel="noreferrer">
        <code>{label}</code>
        <ExternalLink />
      </a>
    );
  if (compact) return <code title={value}>{label}</code>;
  return (
    <CopyValue
      value={value}
      label={t("common.copy") + " " + name}
      fallback={t("resources.copyTheAddress")}
    />
  );
}
