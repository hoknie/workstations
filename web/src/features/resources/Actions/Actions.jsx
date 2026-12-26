import React from "react";
import { LockKeyhole, Play, RotateCw, Square, Terminal } from "lucide-react";

import { ResourceAction } from "#features/resources/ResourceAction";

import { t } from "#i18n";

import { Op } from "#model/operations";
import { labels, running } from "#model/status";
import { can } from "#model/workspace";

import "./Actions.css";

export function Actions({ s, workspace, full = false }) {
  const restart = running(s);
  function action(key, Symbol) {
    if (!can(s, key)) return null;
    const title = t(labels[key]) + " " + (s.title || s.name);
    const compact = !full;
    return (
      <ResourceAction
        key={key}
        workspace={workspace}
        action={key}
        targets={[s]}
        className={(compact ? "icon " : "") + key}
        title={title}
        aria-label={title}
      >
        <Symbol />
        {!compact && t(labels[key])}
      </ResourceAction>
    );
  }
  return (
    <div className={full ? "controls" : "buttons"}>
      {s.readonly && (
        <span className="locked" title={t("common.readOnly")}>
          <LockKeyhole />
          {full && t("common.readOnly")}
        </span>
      )}
      {action(Op.Logs, Terminal)}
      {restart && action(Op.Restart, RotateCw)}
      {restart ? action(Op.Stop, Square) : action(Op.Up, Play)}
    </div>
  );
}
