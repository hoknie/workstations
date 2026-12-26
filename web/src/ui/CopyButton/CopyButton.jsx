import React from "react";
import { Check, Copy } from "lucide-react";

import { useClipboard } from "#hooks/useClipboard";

import { t } from "#i18n";

export function CopyButton({ value, fallback }) {
  const { copy, result } = useClipboard(value);
  return (
    <>
      <button type="button" disabled={!value} onClick={() => copy(value)}>
        {result?.ok ? <Check /> : <Copy />}
        {result?.ok
          ? t("common.copied")
          : result && !fallback
            ? t("common.copyFailed")
            : t("common.copy")}
      </button>
      {fallback && result?.ok === false && (
        <small role="alert">{fallback}</small>
      )}
    </>
  );
}
