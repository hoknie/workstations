import React from "react";
import { CircleAlert, CircleCheck, CircleSlash } from "lucide-react";

import { t } from "#i18n";

import "./ActivityResult.css";

export function ActivityResult({ item }) {
  const [Icon, tone, label] = item.cancelled
    ? [CircleSlash, "gray", t("Cancelled")]
    : item.error
      ? [CircleAlert, "red", t("Error")]
      : [CircleCheck, "green", t("Done")];
  return (
    <span className={"activityResult " + tone}>
      <Icon />
      {label}
    </span>
  );
}
