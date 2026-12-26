import React, { useState } from "react";
import { Check, Copy } from "lucide-react";

import { t } from "#i18n";

import "./CopyValue.css";

export function CopyValue({
  value,
  label = t("common.copy"),
  fallback = t("sharing.copyTheTokenManually"),
}) {
  const [copied, setCopied] = useState(null);
  const [manual, setManual] = useState(null);
  return (
    <div className="copyValue">
      {manual === value ? (
        <label>
          {fallback}
          <input
            readOnly
            autoFocus
            value={value}
            onFocus={(event) => event.target.select()}
          />
        </label>
      ) : (
        <code>{value}</code>
      )}
      <button
        type="button"
        className="icon"
        title={copied === value ? t("common.copied") : label}
        aria-label={label}
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(value);
            setManual(null);
            setCopied(value);
          } catch {
            setCopied(null);
            setManual(value);
          }
        }}
      >
        {copied === value ? <Check /> : <Copy />}
      </button>
    </div>
  );
}
