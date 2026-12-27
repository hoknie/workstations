import React from "react";
import { Play, RotateCw, Square } from "lucide-react";

import { ResourceAction } from "#features/resources/ResourceAction";

import { t } from "#i18n";

import { Op } from "#model/operations";
import { ActionScope, Control } from "#model/resources";
import { filters, labels } from "#model/status";
import { can } from "#model/workspace";

export function GroupActions({
  workspace,
  members,
  scope = ActionScope.Selection,
}) {
  const titles =
    scope === ActionScope.Stack
      ? {
          up: t("resources.startStack"),
          restart: t("resources.restartStack"),
          stop: t("resources.stopStack"),
        }
      : scope === ActionScope.Group
        ? {
            up: t("resources.startGroup"),
            restart: t("resources.restartGroup"),
            stop: t("resources.stopGroup"),
          }
        : null;
  return [
    [Op.Up, Play, filters.Stopped],
    [Op.Restart, RotateCw, filters.Running],
    [Op.Stop, Square, filters.Running],
  ].map(([action, Icon, eligible]) => {
    const targets = members.filter(
      (row) =>
        row.control !== Control.Api &&
        can(row, action) &&
        eligible(row) &&
        (scope !== ActionScope.Stack ||
          (row.control !== Control.Command &&
            (action !== Op.Up || row.stack_start))),
    );
    const { activeJob, job } = workspace;
    const busy =
      activeJob &&
      job.scope === scope &&
      job.action === action &&
      job.names.some((name) => members.some((row) => row.name === name));
    const count = busy ? job.names.length : targets.length;
    return (
      <ResourceAction
        aria-label={
          (titles ? titles[action] : t(labels[action])) + " (" + count + ")"
        }
        key={action}
        workspace={workspace}
        action={action}
        targets={targets}
        scope={scope}
        busy={busy}
        icon={Icon}
        selectedOnly={action === Op.Restart}
        className={titles && action === Op.Up ? "primary" : undefined}
      >
        {titles ? (
          <>
            <span className="actionLong">{titles[action]}</span>
            <span className="actionShort">{t(labels[action])}</span>
          </>
        ) : (
          t(labels[action])
        )}{" "}
        ({count})
      </ResourceAction>
    );
  });
}
