import React from "react";
import { History } from "lucide-react";

import { t } from "#i18n";

import { formatTitle } from "#model/operation";

export function ActivityButton({ items, open }) {
  const label = t("common.activityHistory");
  const title = items.length
    ? label + "\n" + formatTitle(items[0].title)
    : label;
  return (
    <button
      className="icon activityButton"
      onClick={open}
      aria-label={label}
      title={title}
    >
      <History />
    </button>
  );
}
