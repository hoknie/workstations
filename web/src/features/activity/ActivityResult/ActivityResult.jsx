import React from "react";
import { CircleAlert, CircleCheck, CircleSlash } from "lucide-react";

import { t } from "#i18n";

import { Tone } from "#model/appearance";

import "./ActivityResult.css";

export function ActivityResult({ item }) {
  const [Icon, tone, label] = item.cancelled
    ? [CircleSlash, Tone.Gray, t("state.cancelled")]
    : item.error
      ? [CircleAlert, Tone.Red, t("state.error")]
      : [CircleCheck, Tone.Green, t("state.done")];
  return (
    <span className={"activityResult " + tone}>
      <Icon />
      {label}
    </span>
  );
}
