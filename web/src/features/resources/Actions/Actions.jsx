import React from "react";
import { LockKeyhole, Play, RotateCw, Square, Terminal } from "lucide-react";

import { t } from "#i18n";

import { labels, running } from "#model/status";
import { can } from "#model/workspace";

import "./Actions.css";

export function Actions({ s, run, disabled, full = false }) {
  function action(key, Symbol) {
    if (!can(s, key)) return null;
    const title = t(labels[key]) + " " + (s.title || s.name);
    const compact = !full;
    return (
      <button
        key={key}
        className={(compact ? "icon " : "") + key}
        title={title}
        aria-label={title}
        disabled={disabled && key !== "logs"}
        onClick={() => run(key, [s.name])}
      >
        <Symbol />
        {!compact && t(labels[key])}
      </button>
    );
  }
  return (
    <div className={full ? "controls" : "buttons"}>
      {s.readonly && (
        <span className="locked" title={t("Read only")}>
          <LockKeyhole />
          {full && t("Read only")}
        </span>
      )}
      {action("logs", Terminal)}
      {running(s) && action("restart", RotateCw)}
      {running(s) ? action("stop", Square) : action("up", Play)}
    </div>
  );
}
