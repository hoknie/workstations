import React from "react";
import { History } from "lucide-react";

import { t } from "#i18n";

import { formatTitle } from "#model/operation";

import "./ActivityButton.css";

export function ActivityButton({ items, open }) {
  const label = t("Activity history");
  const title = items.length
    ? label + " - " + items.length + "\n" + formatTitle(items[0].title)
    : label;
  return (
    <button
      className="icon activityButton"
      onClick={open}
      aria-label={label}
      title={title}
    >
      <History />
      {items.length > 0 && <span>{items.length}</span>}
    </button>
  );
}
