import React from "react";
import { LockKeyhole, Play, RotateCw, Square, Terminal } from "lucide-react";

import { ResourceAction } from "#features/resources/ResourceAction";
import { TerminalCommands } from "#features/resources/TerminalCommands";

import { t } from "#i18n";

import { resourceFinished } from "#model/operation";
import { JobStage, Op } from "#model/operations";
import { runtimeKey, supportsRuntime } from "#model/runtime";
import { labels, running } from "#model/status";
import { can } from "#model/workspace";

import "./Actions.css";

export function Actions({ s, workspace, full = false }) {
  const { job, activeJob } = workspace;
  const targeted =
    activeJob &&
    job.names?.includes(s.name) &&
    [Op.Up, Op.Restart, Op.Stop].includes(job.action);
  const stage = targeted ? job.resources.get(s.name)?.stage : undefined;
  const finished = targeted && resourceFinished(job.action, stage);
  const inFlight = workspace.resourceCommands?.actions.get(s.name);
  const followUp =
    finished &&
    job.scope &&
    job.background &&
    workspace.online &&
    !workspace.error &&
    job.profile === workspace.data?.profile
      ? workspace.resourceCommands.submit
      : undefined;
  const pending = inFlight || (targeted && !finished ? job.action : null);
  // The workspace snapshot can lag behind the service's final progress event.
  const current =
    finished && workspace.resourceCommands?.completed.get(s.name) !== job.id;
  const restart = pending
    ? pending !== Op.Up
    : current && stage === JobStage.Running
      ? true
      : current && stage === JobStage.Stopped
        ? false
        : running(s);
  function action(key, Icon) {
    if (!can(s, key)) return null;
    const title = t(labels[key]) + " " + (s.title || s.name);
    const compact = !full;
    return (
      <ResourceAction
        key={key}
        workspace={workspace}
        action={key}
        busy={pending === key}
        inFlight={inFlight}
        followUp={followUp}
        icon={Icon}
        targets={[s]}
        className={(compact ? "icon " : "") + key}
        title={title}
        aria-label={title}
      >
        {!compact && t(labels[key])}
      </ResourceAction>
    );
  }
  return (
    <div className={full ? "controls" : "buttons"}>
      {supportsRuntime(workspace.data, s) && (
        <TerminalCommands
          key={runtimeKey(workspace, s)}
          row={s}
          workspace={workspace}
          full={full}
        />
      )}
      {action(Op.Logs, Terminal)}
      {s.readonly && (
        <span className="locked" title={t("common.readOnly")}>
          <LockKeyhole />
          {full && t("common.readOnly")}
        </span>
      )}
      {restart && action(Op.Restart, RotateCw)}
      {restart ? action(Op.Stop, Square) : action(Op.Up, Play)}
    </div>
  );
}
