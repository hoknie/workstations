import React, { useState } from "react";
import { Check, Copy, ExternalLink } from "lucide-react";

import { t } from "#i18n";

import { webUrl } from "#model/workspace";

import "./Address.css";

export function Address({ name, value, compact = false }) {
  const [copied, setCopied] = useState(false);
  const [manual, setManual] = useState(null);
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
      {manual === value ? (
        <label>
          {t("resources.copyTheAddress")}
          <input
            readOnly
            autoFocus
            value={value}
            onFocus={(event) => event.target.select()}
          />
        </label>
      ) : (
        <code>{label}</code>
      )}
      <button
        title={t("common.copy") + " " + name}
        aria-label={t("common.copy") + " " + name}
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(value);
            setManual(null);
            setCopied(true);
          } catch {
            setCopied(false);
            setManual(value);
          }
        }}
      >
        {copied ? <Check /> : <Copy />}
      </button>
    </div>
  );
}
