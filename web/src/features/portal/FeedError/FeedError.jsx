import React from "react";

import { t } from "#i18n";

export function FeedError({ error, retry }) {
  return (
    <p role="alert">
      {error.message || t("portal.requestFailed")}{" "}
      <button onClick={retry}>{t("common.retry")}</button>
    </p>
  );
}
