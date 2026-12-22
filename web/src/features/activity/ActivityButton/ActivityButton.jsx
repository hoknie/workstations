import React from "react";
import { ChevronRight, History } from "lucide-react";

import { ActivityResult } from "#features/activity/ActivityResult";

import { t } from "#i18n";

import { formatTitle } from "#model/operation";

import "#features/activity/heading.css";
import "./ActivityButton.css";

export function ActivityButton({ items, open }) {
  const last = items[0];
  return (
    <button className="last activityButton" onClick={open}>
      <History />
      <span className="activityHeading">
        <strong>
          {t("Activity history")} - {items.length}
        </strong>
        {last && <span>{formatTitle(last.title)}</span>}
      </span>
      {last && <ActivityResult item={last} />}
      <ChevronRight />
    </button>
  );
}
