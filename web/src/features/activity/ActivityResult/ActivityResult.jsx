import React from "react";
import { CircleAlert, CircleCheck, CircleSlash } from "lucide-react";

import { t } from "#i18n";

import "./ActivityResult.css";

export function ActivityResult({ item }) {
  const [Icon, tone, label] = item.cancelled
    ? [CircleSlash, "gray", t("state.cancelled")]
    : item.error
      ? [CircleAlert, "red", t("state.error")]
      : [CircleCheck, "green", t("state.done")];
  return (
    <span className={"activityResult " + tone}>
      <Icon />
      {label}
    </span>
  );
}
