import React from "react";
import { Check, Copy } from "lucide-react";

import { useClipboard } from "#hooks/useClipboard";

import { t } from "#i18n";

import "./CopyValue.css";

export function CopyValue({
  value,
  children,
  framed = false,
  label = t("common.copy"),
  fallback = label,
}) {
  const { copy, result } = useClipboard(value);
  return (
    <div className={framed ? "copyValue framed" : "copyValue"}>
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
        <code>{children ?? value}</code>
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
