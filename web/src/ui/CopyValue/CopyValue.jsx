import React from "react";
import { Check, Copy } from "lucide-react";

import { useClipboard } from "#hooks/useClipboard";

import { t } from "#i18n";

import "./CopyValue.css";

export function CopyValue({
  value,
  label = t("common.copy"),
  fallback = t("sharing.copyTheTokenManually"),
}) {
  const { copy, result } = useClipboard(value);
  return (
    <div className="copyValue">
      {result?.ok === false ? (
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
        title={result?.ok ? t("common.copied") : label}
        aria-label={label}
        onClick={() => copy(value)}
      >
        {result?.ok ? <Check /> : <Copy />}
      </button>
    </div>
  );
}
