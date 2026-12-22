import React, { useState } from "react";
import { Check, Copy, ExternalLink } from "lucide-react";

import { t } from "#i18n";

import { webUrl } from "#model/workspace";

import "./Address.css";

export function Address({ name, value, compact = false }) {
  const [copied, setCopied] = useState(false);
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
    <div className="address">
      <code>{label}</code>
      <button
        title={t("Copy") + " " + name}
        aria-label={t("Copy") + " " + name}
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(value);
            setCopied(true);
          } catch {
            window.prompt(t("Copy the address"), value);
          }
        }}
      >
        {copied ? <Check /> : <Copy />}
      </button>
    </div>
  );
}
